// @vitest-environment jsdom
/**
 * The gateway source against a fake client, one or more tests per row of the
 * tables on #248 and #702 (row ids in the test names): connection (C), the
 * index and conversations (R, D), writes (W), refusals (F), the connect
 * rules of #419 (S), MCP Apps (#384) and an app's review (#436, P). The D
 * rows are the desktop rows of `docs/design/record-subscriptions.md`.
 */
import { createHash } from "node:crypto"
import described from "../../../../../protocol/defaults/agents-described.json"
import { learnAgents } from "../../../../onboarding/model/onboarding"
import {
  type CallOptions,
  NessaConnectionClosedError,
  NessaCredentialUnavailableError,
  RetryableConnectError,
  CallFailed,
  Refusal,
  NessaRpcError,
  questionTargetConversation,
  type ConversationMessage,
  type ConversationPermission,
  type AgentsDescribeResult,
  type AgentsListResult,
} from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import { conversationView } from "../../../../../packages/nessa-client/src/protocol/conversation-validate"
import { HostRefusalError } from "../../../../host/startup-refusals"
import { SessionHealthError } from "../../../../session/adapters/client/dev-session"
import { WorkspaceSourceError, type WorkspaceUpdate } from "../../application/ports"
import { catalogModels } from "../../../model/model-catalog"
import { fixtureCatalog, fixtureListing } from "../in-memory/fixture-catalog"
import { atWork, messageText } from "../../model/transcript"
import { settle, testStore } from "../../testing"
import {
  changeModel,
  followWorkspace,
  loadWorkspace,
  resendMessage,
  sendMessage,
} from "../store/commands"
import { selectNextModel } from "../store/selectors"
import { viewSelection } from "../../application/workspace-state"
import { approvalId } from "./gateway-views"
import {
  deferred,
  gatewayConversationIds,
  fakeGateway,
  GATEWAY_NOW_MS,
  questionKey,
  reviewEntry,
  row,
  view,
  type FakeGateway,
  type Unkeyed,
} from "./fake-gateway"
import {
  gatewaySource,
  refusalOf,
  type GatewayClient,
  type GatewayClock,
} from "./gateway-source"

const { a: conversationA, b: conversationB, s: conversationS } = gatewayConversationIds
const timing = { callMs: 5_000, workspaceCallMs: 20_000, retryMs: 1_000 }
const model = { provider: "anthropic", modelId: "claude-opus-5" }

/** A clock and timers the test moves by hand. */
function manualClock() {
  let now = 1_000_000
  let timers: { at: number; run: () => void; cancelled: boolean }[] = []
  const clock: GatewayClock = {
    now: () => now,
    after(ms, run) {
      const timer = { at: now + ms, run, cancelled: false }
      timers.push(timer)
      return () => {
        timer.cancelled = true
      }
    },
  }
  const advance = async (ms: number) => {
    const until = now + ms
    for (;;) {
      await flush()
      const due = timers
        .filter((timer) => !timer.cancelled && timer.at <= until)
        .sort((a, b) => a.at - b.at)[0]
      if (!due) break
      now = due.at
      due.cancelled = true
      due.run()
    }
    now = until
    timers = timers.filter((timer) => !timer.cancelled)
    await flush()
  }
  return { clock, advance }
}

const flush = async () => {
  for (let i = 0; i < 20; i++) await Promise.resolve()
}

/** Images read back from data URLs, named by their SHA-256 as the window's Web Crypto would. */
const testImageBytes = {
  bytes: async (url: string) => (await fetch(url)).blob(),
  digest: async (bytes: Blob) =>
    `sha256:${createHash("sha256")
      .update(new Uint8Array(await bytes.arrayBuffer()))
      .digest("hex")}`,
}

function started(
  gateway: FakeGateway = fakeGateway(),
  connect: () => Promise<FakeGateway["client"]> = () => Promise.resolve(gateway.client),
) {
  const { clock, advance } = manualClock()
  const source = gatewaySource({ connect, clock, timing, imageBytes: testImageBytes })
  const updates: WorkspaceUpdate[] = []
  const follow = () => source.subscribe((update) => updates.push(update))
  return { gateway, source, updates, follow, advance }
}

const runtime = (modelId: string, agent = "x") => ({
  model: modelId,
  provider: "x",
  workspace: "/",
  agent,
  modelName: "x",
  contextWindowTokens: 1,
  reasoning: false,
})

const lastListed = () => {
  const models = catalogModels(fixtureCatalog)
  const agent = fixtureCatalog.agents[fixtureCatalog.agents.length - 1]
  const model = models.find(
    (each) => each.modelId === agent.models[agent.models.length - 1].modelId,
  )!
  return [model, agent.agent] as const
}

const rpcCode = (code: string, applied: "no" | "unknown" = "unknown") =>
  new NessaRpcError(code, "message text nobody parses", undefined, undefined, applied)

const told = (updates: readonly WorkspaceUpdate[]) =>
  updates.filter((update) => update.kind !== "catalog" && update.kind !== "runtimes")

const kinds = (updates: readonly WorkspaceUpdate[]) =>
  told(updates).map((update) => update.kind)

const quiet = () => vi.spyOn(console, "warn").mockImplementation(() => {})

/** The subscriptions opened for one conversation, in order: each one's options. */
const subscribesOf = (gateway: FakeGateway, id: string) =>
  gateway.calls
    .filter((call) => call.method === "subscribe" && call.args[0] === id)
    .map((call) => call.args[1])

const transcriptsOf = (updates: readonly WorkspaceUpdate[], id: string) =>
  updates.flatMap((update) =>
    update.kind === "transcript" && update.transcript.sessionId === id
      ? [update.transcript]
      : [],
  )

const permission = (
  change: Partial<ConversationPermission> = {},
): Unkeyed<ConversationPermission> => ({
  executionId: "turn",
  permissionId: "p1",
  toolId: "t1",
  title: "Run pnpm test",
  options: [
    // Listed deny first, and labelled nothing like their effect: the effect decides.
    { id: "opt-b", label: "Nope", effect: "deny", remembers: false },
    { id: "opt-a", label: "Sure", effect: "allow", remembers: false },
  ],
  toolName: "bash",
  origin: { kind: "harness" },
  ask: "tool",
  argumentsJson: "{}",
  ...change,
})

const running = (id = "turn") => ({
  executionId: id,
  turn: 0,
  userText: "Run the tests",
  attachments: [],
  files: [],
  status: "running" as const,
  parts: [],
})

describe("the index and the list subscription", () => {
  it("the default gateway fixture conforms to the client view contract", () => {
    expect(conversationView(view(conversationA), conversationA)).toEqual(
      view(conversationA),
    )
  })

  it("C1, R1: connected, lists every conversation in one section and channel, each at its first revision", async () => {
    const { gateway, source } = started()
    gateway.rows.set(conversationA, row(conversationA, { running: true }))
    gateway.rows.set(conversationB, row(conversationB, { title: null, preview: null }))
    const index = await source.index()
    expect(index.sections).toHaveLength(1)
    expect(index.channels).toEqual([
      expect.objectContaining({ sectionId: index.sections[0].id }),
    ])
    expect(index.sessions).toEqual([
      expect.objectContaining({
        id: conversationA,
        channelId: index.channels[0].id,
        title: "Title of a",
        status: "running",
        startedAt: 1_000,
        updatedAt: 2_000,
        pinned: false,
        unread: false,
        revision: 1,
      }),
      expect.objectContaining({
        id: conversationB,
        title: "",
        preview: "",
        status: "idle",
        revision: 1,
      }),
    ])
    expect(gateway.calls.map((call) => call.method).sort()).toEqual([
      "followList",
      "listAgents",
      "listChannels",
    ])
  })

  it("L15: the first load answers on the replay's first frame, and the rest come as sessions", async () => {
    const { gateway, source, updates, follow } = started()
    const ids = ["c1", "c2", "c3", "c4", "c5"]
    ids.forEach((id, at) => gateway.rows.set(id, row(id, { updatedAtMs: 10_000 - at })))
    gateway.firstListParts = 2
    const rest = deferred<void>()
    gateway.firstListRest = rest.promise
    follow()
    const first = (await source.index()).sessions.map((session) => session.id)
    expect(first.slice(0, 2)).toEqual(["c1", "c2"])
    expect(first).not.toContain("c5")
    expect(gateway.count("listChannels")).toBe(1)
    updates.length = 0
    rest.resolve()
    await flush()
    expect(kinds(updates)).toEqual(ids.slice(first.length).map(() => "session"))
    expect((await source.index()).sessions.map((session) => session.id).sort()).toEqual(
      ids,
    )
  })

  it("L15: an index after the first waits out a replay for the whole list", async () => {
    const { gateway, source, follow } = started()
    for (const id of ["c1", "c2", "c3"])
      gateway.rows.set(id, row(id, { updatedAtMs: 10_000 - Number(id.slice(1)) }))
    gateway.firstListParts = 1
    const rest = deferred<void>()
    gateway.firstListRest = rest.promise
    follow()
    await source.index()
    gateway.rows.delete("c3")
    let answered: string[] | undefined
    void source.index().then((index) => {
      answered = index.sessions.map((session) => session.id)
    })
    await flush()
    expect(answered).toBeUndefined()
    rest.resolve()
    await flush()
    expect(answered?.sort()).toEqual(["c1", "c2"])
  })

  it("L15: a list opened again after a whole list keeps it until its replay is whole", async () => {
    const { gateway, source, updates, follow } = started()
    for (const id of ["c1", "c2", "c3"])
      gateway.rows.set(id, row(id, { updatedAtMs: 10_000 - Number(id.slice(1)) }))
    gateway.firstListParts = 1
    follow()
    await source.index()
    await flush()
    gateway.rows.delete("c3")
    gateway.rows.set("c9", row("c9", { updatedAtMs: 20_000 }))
    const rest = deferred<void>()
    gateway.firstListRest = rest.promise
    updates.length = 0
    gateway.endList({ again: true })
    await flush()
    expect(gateway.count("followList")).toBe(2)
    expect(updates).toEqual([])
    rest.resolve()
    await flush()
    expect((await source.index()).sessions.map((session) => session.id).sort()).toEqual([
      "c1",
      "c2",
      "c9",
    ])
  })

  describe("[FOLLOW-032|test|one-read-is-one-step] one read of the list", () => {
    const listed = async () => {
      const it = started()
      it.gateway.rows.set(conversationA, row(conversationA))
      it.gateway.rows.set(conversationB, row(conversationB))
      it.follow()
      await it.source.index()
      await flush()
      it.updates.length = 0
      const leftOut = () => it.updates.filter(({ kind }) => kind === "session-removed")
      return { ...it, leftOut }
    }
    const nothingRuns = {
      live: { part: 0, of: 1, serverNowMs: GATEWAY_NOW_MS, conversations: [] },
    }

    it("takes a chat forked here out of nothing before all of it is told", async () => {
      const { gateway, source, leftOut } = await listed()
      const forked = await source.fork(conversationA, "person")
      gateway.tellList({ more: true, place: "2", change: nothingRuns })
      await flush()
      expect(leftOut()).toEqual([])
      gateway.tellList({ place: "3", change: { rows: [row(forked)] } })
      await flush()
      expect(leftOut()).toEqual([])
      expect((await source.index()).sessions.map(({ id }) => id)).toContain(forked)
    })

    it("does not bring back a chat archived here before all of it is told", async () => {
      const { gateway, source, updates } = await listed()
      await source.archive(conversationA, "person")
      updates.length = 0
      gateway.tellList({ more: true, place: "2", change: nothingRuns })
      gateway.tellList({ place: "3", change: { removed: conversationA } })
      await flush()
      expect(kinds(updates)).not.toContain("session")
    })

    it("answers the first index with chats, not with what runs", async () => {
      const { gateway, source, follow } = started()
      gateway.rows.set(conversationA, row(conversationA))
      gateway.firstListParts = 1
      gateway.firstListRest = new Promise(() => {})
      gateway.rows.set(conversationB, row(conversationB))
      const parts = vi.fn()
      follow()
      const index = source.index().then(parts)
      await flush()
      await index
      expect(parts.mock.calls[0]![0].sessions).toHaveLength(1)
    })

    it("keeps the shared chats when a later follow can't read them", async () => {
      const { gateway, source, leftOut, advance } = await listed()
      const shared = { ...row(conversationS), origin: "Elsewhere" }
      const told = (complete: boolean, ...conversations: (typeof shared)[]) => ({
        shared: { part: 0, of: 1, complete, conversations },
      })
      gateway.tellList({ place: "2", change: told(true, shared) })
      await flush()
      gateway.sharedCanBeRead = false
      gateway.endList({ again: false, refusal: rpcCode("temporarily_unavailable") })
      await advance(timing.retryMs)
      await flush()
      expect(gateway.count("followList")).toBe(2)
      expect(leftOut()).toEqual([])
      expect((await source.index()).sessions.map(({ id }) => id)).toContain(conversationS)
    })
  })

  it("L15: rows in many channels read the channels once on load", async () => {
    const { gateway, source, updates, follow } = started()
    for (const name of ["one", "two", "three"])
      await gateway.createChannel({
        requestId: name,
        name,
        agent: "codex",
        model: "gpt-5",
      })
    gateway.channels.forEach(({ channel }, at) =>
      gateway.rows.set(`c${at}`, { ...row(`c${at}`), channelId: channel.channelId }),
    )
    follow()
    const index = await source.index()
    expect(index.sessions).toHaveLength(3)
    expect(gateway.count("listChannels")).toBe(1)
    expect(kinds(updates)).not.toContain("resync")
  })

  it("C1: lists every channel when the gateway answers them in pages", async () => {
    const { gateway, source } = started()
    gateway.channelsPerPage = 2
    for (const name of ["one", "two", "three", "four"])
      await gateway.createChannel({
        requestId: name,
        name,
        agent: "codex",
        model: "gpt-5",
      })
    const last = gateway.channels[3]?.channel.channelId ?? ""
    gateway.rows.set(conversationA, { ...row(conversationA), channelId: last })
    const index = await source.index()
    expect(index.channels.map((channel) => channel.name).slice(1)).toEqual([
      "one",
      "two",
      "three",
      "four",
    ])
    expect(index.sessions[0]?.channelId).toBe(last)
    expect(gateway.count("listChannels")).toBe(3)
  })

  it("C1: lists the person's channels after the default one, each conversation in its own", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = codexOnly("gpt-5.6-terra")
    await gateway.createChannel({
      requestId: "made",
      name: "design-review",
      folder: "/work/site",
      agent: "codex",
      model: "gpt-5.6-terra",
      approvalMode: "auto",
    })
    const channelId = gateway.channels[0].channel.channelId
    gateway.rows.set(conversationA, { ...row(conversationA), channelId })
    gateway.rows.set(conversationB, row(conversationB))
    const index = await source.index()
    expect(index.channels).toEqual([
      expect.objectContaining({ id: "gateway-conversations", folder: "/workspace" }),
      expect.objectContaining({
        id: channelId,
        name: "design-review",
        folder: "/work/site",
        defaults: {
          model: { provider: "openai", modelId: "gpt-5.6-terra" },
          access: "auto",
        },
      }),
    ])
    const channelOf = (id: string) =>
      index.sessions.find((session) => session.id === id)?.channelId
    expect(channelOf(conversationA)).toBe(channelId)
    expect(channelOf(conversationB)).toBe("gateway-conversations")
  })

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

  const codexOnly = (
    defaultModel: string,
    listed: readonly string[] = [defaultModel],
  ): AgentsListResult => ({
    agents: [
      {
        agent: "codex",
        defaultModel,
        models: listed.map(runnable),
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

  it("AGENTSEL-011: the default channel starts new sessions on the gateway's default agent", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = codexOnly("gpt-5.6-terra")
    const index = await source.index()
    expect(index.channels[0]).toEqual(
      expect.objectContaining({
        id: "gateway-conversations",
        defaults: {
          model: { provider: "openai", modelId: "gpt-5.6-terra" },
          access: "ask",
        },
      }),
    )
  })

  it("AGENTSEL-011: no index is answered before the gateway's default agent is first read", async () => {
    const warned = quiet()
    const { gateway, source } = started()
    gateway.once("listAgents", () => Promise.reject(new Error("lost")))
    await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
    gateway.agentsCatalog = codexOnly("gpt-5.6-sol")
    expect((await source.index()).channels[0].defaults?.model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-sol",
    })
    gateway.once("listAgents", () => Promise.reject(new Error("lost again")))
    expect((await source.index()).channels[0].defaults?.model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-sol",
    })
    expect(warned).toHaveBeenCalledTimes(1)
  })

  it("AGENTSEL-011: over every order of answers, the default channel holds the newest default read", async () => {
    type Answer = "terra" | "sol" | "lost" | "unlisted"
    const answers: readonly Answer[] = ["terra", "sol", "lost", "unlisted"]
    const sequences = answers.flatMap((a) =>
      answers.flatMap((b) => answers.map((c) => [a, b, c] as const)),
    )
    const modelOf: Record<Exclude<Answer, "lost">, string> = {
      terra: "gpt-5.6-terra",
      sol: "gpt-5.6-sol",
      unlisted: "not-in-the-catalogue",
    }
    quiet()
    for (const sequence of sequences) {
      const { gateway, source } = started()
      let read = false
      let expected: string | undefined
      for (const answer of sequence) {
        if (answer === "lost")
          gateway.once("listAgents", () => Promise.reject(new Error("lost")))
        else {
          gateway.agentsCatalog = codexOnly(
            modelOf[answer],
            answer === "unlisted" ? [] : [modelOf[answer]],
          )
          expected = answer === "unlisted" ? undefined : modelOf[answer]
        }
        if (answer === "lost" && !read) {
          await expect(source.index(), sequence.join(" ")).rejects.toMatchObject({
            reason: "unavailable",
          })
          continue
        }
        read = true
        const shown = (await source.index()).channels[0].defaults?.model.modelId
        expect(shown, sequence.join(" ")).toBe(expected)
      }
    }
  })

  it("AGENTSEL-011: a channels read that fails still starts the held default channel on the default read", async () => {
    quiet()
    const { gateway, source } = started()
    gateway.agentsCatalog = codexOnly("gpt-5.6-terra")
    gateway.once("listChannels", () => Promise.reject(new Error("lost")))
    expect((await source.index()).channels[0].defaults?.model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-terra",
    })
  })

  it("AGENTSEL-011: a default model the gateway does not list starts on another model the default agent runs", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = {
      ...codexOnly("not-in-the-catalogue"),
      agents: [
        {
          agent: "codex",
          defaultModel: "not-in-the-catalogue",
          models: [runnable("gpt-5.6-sol")],
          launchSource: "default",
        },
      ],
    }
    expect((await source.index()).channels[0].defaults?.model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-sol",
    })
  })

  it("AGENTSEL-011: a failed first read of the default agent is read again on the retry clock, with no one asking", async () => {
    quiet()
    const { gateway, source, updates, follow, advance } = started()
    follow()
    gateway.agentsCatalog = codexOnly("gpt-5.6-sol")
    gateway.once("listAgents", () => Promise.reject(new Error("lost")))
    await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
    updates.length = 0
    await advance(timing.retryMs)
    expect(kinds(updates)).toContain("resync")
    expect((await source.index()).channels[0].defaults?.model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-sol",
    })
  })

  it("AGENTSEL-011: rows listed before the default agent is read are said again on its model once it is", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = codexOnly("gpt-5.6-terra")
    gateway.rows.set(conversationA, row(conversationA))
    const held = deferred<void>()
    const catalog = gateway.agentsCatalog
    gateway.once("listAgents", () => held.promise.then(() => catalog))
    follow()
    const index = source.index()
    await flush()
    held.resolve()
    expect((await index).sessions[0].model).toEqual({
      provider: "openai",
      modelId: "gpt-5.6-terra",
    })
    const said = updates.flatMap((update) =>
      update.kind === "session" && update.session.id === conversationA
        ? [update.session.model]
        : [],
    )
    expect(said.at(-1)).toEqual({ provider: "openai", modelId: "gpt-5.6-terra" })
  })

  it("AGENTSEL-011: every channel says which agents its gateway runs, each on its listed starting model", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = {
      ...codexOnly("gpt-5.6-terra"),
      agents: [
        {
          agent: "codex",
          defaultModel: "gpt-5.6-terra",
          models: [runnable("gpt-5.6-terra")],
          launchSource: "default",
        },
        { agent: "kiro", defaultModel: "unlisted", models: [], launchSource: "default" },
      ],
    }
    await gateway.createChannel({
      requestId: "made",
      name: "made",
      agent: "codex",
      model: "gpt-5.6-sol",
    })
    const starts = [
      { agent: "codex", model: { provider: "openai", modelId: "gpt-5.6-terra" } },
    ]
    for (const channel of (await source.index()).channels)
      expect(channel.agents, channel.id).toEqual(starts)
  })

  it("AGENTSEL-011: a model id another agent's catalogue entry uses is not the default agent's", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = {
      ...codexOnly("unused"),
      agents: [
        {
          agent: "kiro",
          defaultModel: "claude-sonnet-5",
          models: [runnable("kiro_planner")],
          launchSource: "default",
        },
      ],
      defaultAgent: "kiro",
    }
    expect((await source.index()).channels[0].defaults?.model).toEqual({
      provider: "kiro",
      modelId: "kiro_planner",
    })
  })

  it("AGENTSEL-011: a made channel on a model the gateway does not list starts on another model its agent runs", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = {
      ...codexOnly("gpt-5.6-terra"),
      agents: [
        {
          agent: "codex",
          defaultModel: "gpt-5.6-terra",
          models: [runnable("gpt-5.6-luna")],
          launchSource: "default",
        },
      ],
    }
    await gateway.createChannel({
      requestId: "made",
      name: "newer",
      folder: "/work/site",
      agent: "codex",
      model: "gpt-7-unreleased",
      approvalMode: "auto",
    })
    const channelId = gateway.channels[0].channel.channelId
    const made = (await source.index()).channels.find(
      (channel) => channel.id === channelId,
    )
    expect(made?.defaults?.model).toEqual({ provider: "openai", modelId: "gpt-5.6-luna" })
  })

  it("AGENTSEL-011: a default agent running no model the gateway lists gives the default channel no defaults", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = codexOnly("not-in-the-catalogue", [])
    expect((await source.index()).channels[0].defaults).toBeUndefined()
  })

  it("C1: a session in a channel made since the index was read resyncs, once per channel", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    await source.index()
    // Another window makes a channel and starts a conversation in it.
    await gateway.createChannel({
      requestId: "elsewhere",
      name: "design-review",
      agent: "codex",
      model: "gpt-5",
    })
    const channelId = gateway.channels[0].channel.channelId
    gateway.rows.set(conversationA, { ...row(conversationA), channelId })
    updates.length = 0
    gateway.publishList()
    await flush()
    expect(kinds(updates)).toEqual(["session", "resync"])
    const index = await source.index()
    expect(index.channels.map((channel) => channel.id)).toContain(channelId)
    expect(
      index.sessions.find((session) => session.id === conversationA)?.channelId,
    ).toBe(channelId)
    // Said again, it is known now: no second resync.
    updates.length = 0
    gateway.rows.set(conversationA, {
      ...row(conversationA),
      channelId,
      title: "renamed",
    })
    gateway.publishList()
    await flush()
    expect(kinds(updates)).toEqual(["session"])
  })

  it("C1: a resync whose channel list fails asks again on the session's next frame", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    await source.index()
    await gateway.createChannel({
      requestId: "elsewhere",
      name: "design-review",
      agent: "codex",
      model: "gpt-5",
    })
    const channelId = gateway.channels[0].channel.channelId
    gateway.rows.set(conversationA, { ...row(conversationA), channelId })
    updates.length = 0
    gateway.publishList()
    await flush()
    expect(kinds(updates)).toEqual(["session", "resync"])
    gateway.once("listChannels", () => Promise.reject(new Error("lost")))
    const warn = console.warn
    console.warn = () => {}
    try {
      await source.index()
    } finally {
      console.warn = warn
    }
    updates.length = 0
    gateway.rows.set(conversationA, { ...row(conversationA), channelId, title: "again" })
    gateway.publishList()
    await flush()
    expect(kinds(updates)).toEqual(["session", "resync"])
  })

  it("C1: a list of channels that fails keeps the channels last listed", async () => {
    const { gateway, source } = started()
    await gateway.createChannel({
      requestId: "made",
      name: "design-review",
      agent: "codex",
      model: "gpt-5",
    })
    await source.index()
    gateway.once("listChannels", () => Promise.reject(new Error("lost")))
    const warn = console.warn
    console.warn = () => {}
    try {
      const again = await source.index()
      expect(again.channels.map((channel) => channel.name)).toEqual([
        "Conversations",
        "design-review",
      ])
    } finally {
      console.warn = warn
    }
  })

  it("R1: the index again keeps every revision, from the list already followed", async () => {
    const { gateway, source } = started()
    gateway.rows.set(conversationA, row(conversationA))
    await source.index()
    expect((await source.index()).sessions[0].revision).toBe(1)
    expect(gateway.count("followList")).toBe(1)
  })

  it("D1: a listener opens one list subscription and one follow of the agents, and nothing is asked on a timer", async () => {
    const { gateway, follow, advance } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await advance(timing.callMs * 3)
    expect(gateway.calls.map((call) => call.method).sort()).toEqual([
      "followAgents",
      "followList",
    ])
  })

  it("S1: a list frame says a changed summary at its next revision, and an unchanged one not at all", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    updates.length = 0
    gateway.publishList()
    await flush()
    expect(updates).toEqual([])
    gateway.rows.set(
      conversationA,
      row(conversationA, { preview: "Something new", updatedAtMs: 3_000 }),
    )
    gateway.publishList()
    await flush()
    expect(updates).toEqual([
      {
        kind: "session",
        session: expect.objectContaining({
          id: conversationA,
          preview: "Something new",
          revision: 2,
        }),
      },
    ])
  })

  it("S2, S3: a session archived elsewhere is taken out, and listed again outranks its removal", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    updates.length = 0
    gateway.rows.delete(conversationA)
    gateway.publishList()
    await flush()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.publishList()
    await flush()
    expect(updates).toEqual([
      { kind: "session-removed", sessionId: conversationA, revision: 2 },
      {
        kind: "session",
        session: expect.objectContaining({ id: conversationA, revision: 3 }),
      },
    ])
  })

  it("D9: a list follow that is over is a gap: opened again on the retry clock, never at once, and its first whole list resyncs once", async () => {
    const { gateway, source, updates, follow, advance } = started()
    follow()
    await source.index()
    updates.length = 0
    gateway.endList({ again: false, refusal: rpcCode("temporarily_unavailable") })
    await advance(timing.retryMs - 1)
    expect(gateway.count("followList")).toBe(1)
    await advance(1)
    expect(gateway.count("followList")).toBe(2)
    expect(updates).toEqual([{ kind: "resync" }])
    gateway.publishList()
    await flush()
    expect(updates).toEqual([{ kind: "resync" }])
  })

  it("D3 (list): a list follow the gateway ends for now comes back by itself, and is no gap", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    await source.index()
    gateway.endList({ again: true })
    await flush()
    expect(gateway.count("followList")).toBe(2)
    expect(kinds(updates)).not.toContain("resync")
  })

  it("S9′: an index refused on a held client is a gap the next list frame resyncs", async () => {
    const { gateway, source, follow, advance, updates } = started()
    follow()
    await source.index()
    // The list opened again at once after it lagged is refused; so is the index.
    for (let i = 0; i < 2; i++)
      gateway.once("followList", () => Promise.reject(rpcCode("temporarily_unavailable")))
    gateway.endList({ again: true })
    await flush()
    await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
    updates.length = 0
    await advance(timing.retryMs)
    expect(kinds(updates)).toEqual(["resync"])
  })
})

describe("conversations", () => {
  it("says when the view left history out, and a later whole view replaces those messages", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    const turn = (executionId: string, userText: string, said: string) => ({
      executionId,
      turn: 0,
      userText,
      attachments: [],
      files: [],
      status: "completed" as const,
      parts: [{ offset: 0, kind: "text" as const, text: said, toolId: "", noticeId: "" }],
    })
    gateway.views.set(
      "a",
      view("a", {
        truncated: true,
        transcriptState: "stale",
        messages: [turn("e1", "recent", "still here")],
      }),
    )
    const first = await source.transcript("a")
    expect(first.history).toEqual({ omitted: true, unconfirmed: true })
    expect(first.messages.map(messageText)).toEqual(["recent", "still here"])
    gateway.views.set(
      "a",
      view("a", {
        truncated: false,
        transcriptState: "complete",
        messages: [turn("e2", "next", "the rest")],
      }),
    )
    gateway.publish("a")
    await flush()
    const replaced = transcriptsOf(updates, "a").at(-1)
    expect(replaced?.history).toBeUndefined()
    expect(replaced?.messages.map(messageText)).toEqual(["next", "the rest"])
    expect(new Set(replaced?.messages.map((message) => message.id)).size).toBe(
      replaced?.messages.length,
    )
  })

  it("R3: a transcript subscribes, sends no create, and reads at its first revision", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationA, view(conversationA))
    const transcript = await source.transcript(conversationA)
    expect(transcript).toMatchObject({ sessionId: conversationA, revision: 1 })
    expect(gateway.calls).toEqual([{ method: "subscribe", args: [conversationA, {}] }])
  })

  it("D20: a transcript of a conversation followed is the view held, with no second subscription", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationA, view(conversationA))
    await source.transcript(conversationA)
    expect(await source.transcript(conversationA)).toMatchObject({
      sessionId: conversationA,
      revision: 1,
    })
    expect(gateway.count("subscribe")).toBe(1)
  })

  it("R6, D2: a frame a person would see differently is the next transcript, whatever its revision; one that differs only in its revision is the same transcript", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    gateway.views.set(conversationA, view(conversationA, { revision: "x" }))
    expect((await source.transcript(conversationA)).revision).toBe(1)
    gateway.publish(conversationA)
    await flush()
    expect(transcriptsOf(updates, conversationA)).toHaveLength(1)
    // A fresh fold numbers the same content anew: nothing to say.
    gateway.views.set(conversationA, view(conversationA, { revision: "y" }))
    gateway.publish(conversationA)
    await flush()
    expect(transcriptsOf(updates, conversationA)).toHaveLength(1)
    // A live fact changes without the fold's revision: said.
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "y", title: "Renamed" }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(transcriptsOf(updates, conversationA).map((said) => said.revision)).toEqual([
      1, 2,
    ])
    expect((await source.transcript(conversationA)).revision).toBe(2)
  })

  it("D2: a frame that differs only in the gateway's time it was stamped with is the same transcript", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    gateway.views.set(conversationA, view(conversationA))
    await source.transcript(conversationA)
    gateway.views.set(
      conversationA,
      view(conversationA, { serverNowMs: GATEWAY_NOW_MS + 5_000 }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(transcriptsOf(updates, conversationA)).toHaveLength(1)
  })

  it("a review's deadline is put on the window's clock as its frame arrives, whatever the gateway's clock reads", async () => {
    // The window's clock is the manual one, far behind the gateway's.
    const { gateway, source } = started()
    gateway.views.set(
      conversationA,
      view(conversationA, {
        messages: [running()],
        permissions: [
          permission({
            deadline: {
              waitMs: 30_000,
              dueAtMs: GATEWAY_NOW_MS + 30_000,
              effect: "deny",
              reason: "No human answered in time.",
              stopsTurn: false,
            },
          }),
        ],
      }),
    )
    await source.transcript(conversationA)
    // Read whole from its live owner, then put on the window's clock.
    await flush()
    const transcript = await source.transcript(conversationA)
    expect(transcript.approvals[0]?.deadline?.dueAtMs).toBe(1_000_000 + 30_000)
  })

  it("a summary says a session waits on the person when its conversation holds a question", async () => {
    const { gateway, source, updates, follow } = started()
    const question = {
      executionId: "turn",
      questionId: "q1",
      message: "Where should this land?",
      questions: [
        {
          key: "where",
          prompt: "Pick a place",
          multiSelect: false,
          freeText: false,
          required: true,
          options: [{ value: "here", label: "Here" }],
        },
      ],
    }
    const otherQuestion = {
      ...question,
      questionId: "q2",
      message: "What priority should this have?",
      questions: [
        {
          ...question.questions[0],
          key: "priority",
          prompt: "Pick a priority",
          options: [{ value: "high", label: "High" }],
        },
      ],
    }
    gateway.rows.set("a", row("a", { running: true }))
    gateway.views.set(
      "a",
      view("a", { messages: [running()], questions: [question, otherQuestion] }),
    )
    await source.index()
    follow()
    await source.transcript("a")
    await flush()
    expect(updates).toContainEqual({
      kind: "session",
      session: expect.objectContaining({ id: "a", status: "needs-you", revision: 2 }),
    })
    expect(transcriptsOf(updates, "a").at(-1)?.questions).toEqual([
      expect.objectContaining({ questionId: "q1", message: "Where should this land?" }),
      expect.objectContaining({
        questionId: "q2",
        message: "What priority should this have?",
      }),
    ])
    await source.answerQuestion(
      "a",
      "turn",
      "q1",
      [{ key: "where", values: ["here"] }],
      "person",
      questionKey(question),
    )
    const answerCall = gateway.calls.find((call) => call.method === "answerQuestion")
    if (!answerCall) throw new Error("expected the gateway to answer the question")
    expect(questionTargetConversation(answerCall.args[0])).toBe("a")
    expect(answerCall.args[0]).toMatchObject({
      executionId: "turn",
      questionId: "q1",
      message: "Where should this land?",
      questions: [{ key: "where", options: [{ value: "here", label: "Here" }] }],
    })
    expect(answerCall?.args[1]).toEqual([
      { key: "where", values: ["here"], ownWords: null },
    ])
    gateway.publish("a")
    await flush()
    expect(transcriptsOf(updates, "a").at(-1)?.questions).toEqual([
      expect.objectContaining({ questionId: "q2" }),
    ])
  })

  it("reads a question once for the chat and the list row, and answers it from that read", async () => {
    const { gateway, source, follow } = started()
    const question = {
      executionId: "turn",
      questionId: "q1",
      message: "Where should this land?",
      questions: [
        {
          key: "where",
          prompt: "Pick a place",
          multiSelect: false,
          freeText: false,
          required: true,
          options: [{ value: "here", label: "Here" }],
        },
      ],
    }
    const key = questionKey(question)
    gateway.rows.set(
      "a",
      row("a", {
        running: true,
        questions: [{ question: key, message: question.message }],
      }),
    )
    gateway.views.set("a", view("a", { messages: [running()], questions: [question] }))
    await source.index()
    follow()
    await flush()
    // The chat is opened: what it shows is the read the list row began.
    await source.transcript("a")
    await flush()
    expect(gateway.count("questionReview")).toBe(1)
    await source.answerQuestion(
      "a",
      "turn",
      "q1",
      [{ key: "where", values: ["here"] }],
      "person",
      key,
    )
    expect(gateway.count("answerQuestion")).toBe(1)
  })

  it("declines a question with a null answer and refuses one the view does not list", async () => {
    const { gateway, source } = started()
    const asked = {
      executionId: "turn",
      questionId: "q1",
      message: "Where should this land?",
      questions: [
        {
          key: "where",
          prompt: "Pick a place",
          multiSelect: false,
          freeText: false,
          required: false,
          options: [{ value: "here", label: "Here" }],
        },
      ],
    }
    gateway.views.set("a", view("a", { messages: [running()], questions: [asked] }))
    await source.transcript("a")
    await flush()
    await source.answerQuestion("a", "turn", "q1", null, "agent", questionKey(asked))
    expect(gateway.calls.find((call) => call.method === "answerQuestion")?.args[1]).toBe(
      null,
    )
    gateway.publish("a")
    await flush()
    await expect(
      source.answerQuestion("a", "turn", "q1", null, "person", questionKey(asked)),
    ).rejects.toMatchObject({ reason: "not-waiting" })
    expect(gateway.count("answerQuestion")).toBe(1)
  })

  it("stops the execution the gateway's peek names, in a view that left a review out", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set("a", row("a", { running: true }))
    gateway.views.set(
      "a",
      view("a", {
        messages: [running()],
        truncated: true,
        interactionViewError:
          "A pending tool review exceeds the display limit; no choices were silently removed.",
      }),
    )
    gateway.active.set("a", "turn")
    await source.index()
    follow()
    const shown = await source.transcript("a")
    expect(shown.approvals).toEqual([])
    expect(atWork(shown)).toBe(true)
    await source.stop("a", "person")
    expect(gateway.calls.find((call) => call.method === "stop")?.args).toEqual([
      "a",
      "turn",
    ])
    gateway.publish("a")
    await flush()
    expect(atWork(transcriptsOf(updates, "a").at(-1))).toBe(false)
  })

  it("says there is nothing to stop when a message still says running after its turn stopped", async () => {
    const { gateway, source } = started()
    // The projection keeps a stopped turn running until its result is
    // committed; the peek knows no turn is active.
    gateway.views.set("a", view("a", { messages: [running()] }))
    expect(atWork(await source.transcript("a"))).toBe(true)
    await expect(source.stop("a", "person")).rejects.toMatchObject({
      reason: "not-waiting",
    })
    expect(gateway.count("peek")).toBe(1)
    expect(gateway.count("stop")).toBe(0)
    expect(gateway.views.get("a")?.messages[0]?.status).toBe("running")
  })

  it("stops nothing when the connection dropped while it was asked which turn is active", async () => {
    const { gateway, source } = started()
    gateway.views.set("a", view("a", { messages: [running("first")] }))
    gateway.active.set("a", "first")
    await source.transcript("a")
    const answer = deferred<void>()
    gateway.once("peek", (normal) => answer.promise.then(normal))
    const stopping = source.stop("a", "person").catch((error: unknown) => error)
    await flush()
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    gateway.active.set("a", "second")
    gateway.setState({ status: "connected" })
    answer.resolve()
    expect(await stopping).toMatchObject({ reason: "unavailable" })
    expect(gateway.count("stop")).toBe(0)
  })

  it("withdraws a turn the person queued when none is active, so it never runs", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set("a", row("a"))
    gateway.views.set("a", view("a", { messages: [{ ...running(), status: "queued" }] }))
    await source.index()
    follow()
    expect(atWork(await source.transcript("a"))).toBe(true)
    await source.stop("a", "person")
    const withdrawn = gateway.calls.filter((call) => call.method === "withdraw")
    expect(
      withdrawn.map((call) => (call.args[0] as { executionId: string }).executionId),
    ).toEqual(["turn"])
    gateway.publish("a")
    await flush()
    expect(atWork(transcriptsOf(updates, "a").at(-1))).toBe(false)
  })

  it("withdraws the queued turns before stopping the active one", async () => {
    const { gateway, source } = started()
    gateway.views.set(
      "a",
      view("a", {
        messages: [running("now"), { ...running("next"), status: "queued" }],
      }),
    )
    gateway.active.set("a", "now")
    await source.transcript("a")
    await source.stop("a", "person")
    expect(
      gateway.calls
        .filter((call) => call.method === "withdraw" || call.method === "stop")
        .map((call) => [
          call.method,
          call.method === "stop"
            ? call.args[1]
            : (call.args[0] as { executionId: string }).executionId,
        ]),
    ).toEqual([
      ["withdraw", "next"],
      ["stop", "now"],
    ])
    expect(gateway.views.get("a")?.messages.map((turn) => turn.status)).toEqual([
      "cancelled",
      "cancelled",
    ])
  })

  it("an answer the client finds stale before sending is not waiting", async () => {
    const { gateway, source } = started()
    const question = {
      executionId: "turn",
      questionId: "q1",
      message: "Where should this land?",
      questions: [
        {
          key: "where",
          prompt: "Pick a place",
          multiSelect: false,
          freeText: false,
          required: true,
          options: [{ value: "here", label: "Here" }],
        },
      ],
    }
    gateway.views.set("a", view("a", { messages: [running()], questions: [question] }))
    await source.transcript("a")
    await flush()

    // Asked again under the same identities: a question of its own, listed
    // under its own key.
    const again = "c".repeat(32)
    gateway.views.set(
      "a",
      view("a", {
        messages: [running()],
        questions: [
          {
            ...question,
            question: again,
            questions: [
              {
                ...question.questions[0],
                options: [{ value: "there", label: "There" }],
              },
            ],
          },
        ],
      }),
    )
    gateway.publish("a")
    await flush()

    const answerQuestion = vi
      .spyOn(gateway.client.chat, "answerQuestion")
      .mockRejectedValue(
        new TypeError("Select a field and choice offered by the captured question"),
      )
    await expect(
      source.answerQuestion(
        "a",
        "turn",
        "q1",
        [{ key: "where", values: ["here"] }],
        "person",
        again,
      ),
    ).rejects.toMatchObject({ reason: "not-waiting" })

    expect(answerQuestion).toHaveBeenCalledWith(
      expect.objectContaining({
        executionId: "turn",
        questionId: "q1",
        questions: [
          expect.objectContaining({
            key: "where",
            options: [{ value: "there", label: "There" }],
          }),
        ],
      }),
      [{ key: "where", values: ["here"], ownWords: null }],
    )
    expect(gateway.count("answerQuestion")).toBe(0)
  })

  it("shows a withheld-review notice without saying the session waits on the person", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set("a", row("a"))
    gateway.views.set(
      "a",
      view("a", {
        messages: [{ ...running(), status: "completed" }],
        interactionViewError: "A review was left out of this view.",
      }),
    )
    await source.index()
    follow()
    const transcript = await source.transcript("a")
    expect(transcript.interactionNotice).toBe("A review was left out of this view.")
    expect(updates).not.toContainEqual({
      kind: "session",
      session: expect.objectContaining({ id: "a", status: "needs-you" }),
    })
  })

  it("a summary says a session waits on the person when its conversation asks", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA, { running: true }))
    gateway.views.set(
      conversationA,
      view(conversationA, { messages: [running()], permissions: [permission()] }),
    )
    await source.index()
    follow()
    await source.transcript(conversationA)
    expect(updates).toContainEqual({
      kind: "session",
      session: expect.objectContaining({
        id: conversationA,
        status: "needs-you",
        revision: 2,
      }),
    })
  })

  it("a summary is said again when what its conversation runs on comes to be known", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = fixtureListing
    const [listed, agent] = lastListed()
    gateway.rows.set(conversationA, row(conversationA))
    await source.index()
    follow()
    gateway.views.set(
      conversationA,
      view(conversationA, {
        model: listed.modelId,
        runtime: runtime(listed.modelId, agent),
      }),
    )
    await source.transcript(conversationA)
    expect(updates).toContainEqual({
      kind: "session",
      session: expect.objectContaining({
        revision: 2,
        model: { provider: listed.provider, modelId: listed.modelId },
      }),
    })
  })

  it("D3: a lagging subscription is opened again at once from the cursor last applied", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    gateway.views.set(conversationA, view(conversationA))
    await source.transcript(conversationA)
    gateway.publish(conversationA)
    gateway.publish(conversationA)
    await flush()
    gateway.end(conversationA, {
      reason: "lagging",
      lastDelivered: gateway.cursor(conversationA),
    })
    await flush()
    expect(subscribesOf(gateway, conversationA)).toEqual([
      {},
      { after: { incarnation: "history-1", position: "3" } },
    ])
    expect(kinds(updates)).not.toContain("resync")
  })

  it("D8: a frame behind the cursor applied in the same history is not applied; one from another history is", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    gateway.views.set(conversationA, view(conversationA, { revision: "1", title: "1" }))
    await source.transcript(conversationA)
    gateway.views.set(conversationA, view(conversationA, { revision: "2", title: "2" }))
    gateway.publish(conversationA)
    await flush()
    gateway.rewind(conversationA, 0)
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "behind", title: "behind" }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(transcriptsOf(updates, conversationA).map((said) => said.revision)).toEqual([
      1, 2,
    ])
    gateway.incarnation = "history-2"
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "replaced", title: "replaced" }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(transcriptsOf(updates, conversationA).map((said) => said.revision)).toEqual([
      1, 2, 3,
    ])
  })

  it("D19: a cursor ahead of the history the gateway holds opens once more without it", async () => {
    const { gateway, source, updates, follow } = started()
    follow()
    gateway.views.set(conversationA, view(conversationA))
    await source.transcript(conversationA)
    gateway.publish(conversationA)
    await flush()
    gateway.rewind(conversationA, 1)
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    gateway.setState({ status: "connected" })
    await flush()
    expect(subscribesOf(gateway, conversationA)).toEqual([
      {},
      { after: { incarnation: "history-1", position: "2" } },
      {},
    ])
    expect(gateway.live(conversationA)).toBe(1)
    // Started over: the view is said again, at the conversation's next count.
    expect(transcriptsOf(updates, conversationA).map((said) => said.revision)).toEqual([
      1, 2,
    ])
    expect(kinds(updates)).not.toContain("session-removed")
  })

  it("D4: a subscription the gateway ends as not found takes the session out, and is opened no more", async () => {
    const { gateway, source, updates, follow, advance } = started()
    gateway.rows.set(conversationA, row(conversationA, { running: true }))
    gateway.views.set(conversationA, view(conversationA))
    follow()
    await source.index()
    await source.transcript(conversationA)
    gateway.end(conversationA, { reason: "refused", code: "conversation_not_found" })
    await flush()
    expect(updates).toContainEqual({
      kind: "session-removed",
      sessionId: conversationA,
      revision: 2,
    })
    expect((await source.index()).sessions).toEqual([])
    await expect(source.transcript(conversationA)).rejects.toMatchObject({
      reason: "unknown-session",
    })
    await advance(timing.retryMs * 3)
    expect(gateway.count("subscribe")).toBe(1)
    expect(kinds(updates)).not.toContain("resync")
  })

  it("F1: a conversation the gateway does not hold is an unknown session, taken out", async () => {
    const { source, updates, follow } = started()
    follow()
    await expect(source.transcript("missing")).rejects.toMatchObject({
      reason: "unknown-session",
    })
    expect(kinds(updates)).toEqual(["session-removed"])
  })

  it("D10: a subscription that ends too large, or with a frame the client could not read, is let go: no retry, no gap; asked again it follows again", async () => {
    for (const reason of ["too_large", "invalid_frame"] as const) {
      const warn = quiet()
      const { gateway, source, updates, follow, advance } = started()
      gateway.views.set(conversationA, view(conversationA))
      follow()
      await source.transcript(conversationA)
      gateway.end(conversationA, { reason })
      await advance(timing.retryMs * 3)
      expect(gateway.count("subscribe")).toBe(1)
      expect(kinds(updates)).not.toContain("resync")
      expect(warn).toHaveBeenCalled()
      await expect(source.transcript(conversationA)).resolves.toMatchObject({
        sessionId: conversationA,
      })
      expect(gateway.count("subscribe")).toBe(2)
      warn.mockRestore()
    }
  })

  it("R11: a subscription refused for good is not followed, is no gap, and Try Again follows it again", async () => {
    const warn = quiet()
    const { gateway, source, updates, follow, advance } = started()
    gateway.views.set(conversationA, view(conversationA))
    follow()
    gateway.once("subscribe", () =>
      Promise.reject(rpcCode("conversation_state_unreadable")),
    )
    await expect(source.transcript(conversationA)).rejects.toMatchObject({
      reason: "not-supported",
    })
    await advance(timing.retryMs * 3)
    expect(gateway.count("subscribe")).toBe(1)
    expect(kinds(updates)).not.toContain("resync")
    await expect(source.transcript(conversationA)).resolves.toMatchObject({
      sessionId: conversationA,
    })
    expect(gateway.live(conversationA)).toBe(1)
    warn.mockRestore()
  })

  it("R3, D15: a subscription that could not open is opened again on the retry clock, and the next list frame resyncs", async () => {
    const { gateway, source, updates, follow, advance } = started()
    gateway.rows.set(conversationA, row(conversationA, { running: true }))
    gateway.views.set(conversationA, view(conversationA))
    follow()
    await source.index()
    gateway.once("subscribe", () => Promise.reject(rpcCode("temporarily_unavailable")))
    await expect(source.transcript(conversationA)).rejects.toMatchObject({
      reason: "unavailable",
    })
    await advance(timing.retryMs - 1)
    expect(gateway.count("subscribe")).toBe(1)
    await advance(1)
    expect(gateway.count("subscribe")).toBe(2)
    expect(transcriptsOf(updates, conversationA)).toEqual([
      expect.objectContaining({ sessionId: conversationA, revision: 1 }),
    ])
    await advance(timing.retryMs * 3)
    expect(kinds(updates)).not.toContain("resync")
    gateway.publishList()
    await flush()
    expect(kinds(updates)).toContain("resync")
  })

  it("D16: a subscription that ends as the gateway stops it waits the retry clock, then opens from its cursor", async () => {
    const { gateway, source, follow, advance } = started()
    gateway.views.set(conversationA, view(conversationA))
    follow()
    await source.transcript(conversationA)
    gateway.end(conversationA, { reason: "source_closed" })
    await flush()
    expect(gateway.count("subscribe")).toBe(1)
    await advance(timing.retryMs)
    expect(subscribesOf(gateway, conversationA)).toEqual([
      {},
      { after: { incarnation: "history-1", position: "1" } },
    ])
  })

  it("D17: the retry clock runs only while someone listens, and stops when the last one leaves", async () => {
    const { gateway, source, follow, advance } = started()
    gateway.views.set(conversationA, view(conversationA))
    gateway.views.set(conversationB, view(conversationB))
    // No listener: nothing is opened again.
    gateway.once("subscribe", () => Promise.reject(rpcCode("temporarily_unavailable")))
    await expect(source.transcript(conversationA)).rejects.toMatchObject({
      reason: "unavailable",
    })
    await advance(timing.retryMs * 3)
    expect(gateway.count("subscribe")).toBe(1)
    // A listener who leaves before the clock runs takes it with them.
    const stop = follow()
    await flush()
    gateway.once("subscribe", () => Promise.reject(rpcCode("temporarily_unavailable")))
    await expect(source.transcript(conversationB)).rejects.toMatchObject({
      reason: "unavailable",
    })
    const opened = gateway.count("subscribe") + gateway.count("followList")
    stop()
    await advance(timing.retryMs * 3)
    expect(gateway.count("subscribe") + gateway.count("followList")).toBe(opened)
  })

  it("D7: past the published limit the conversation opened least recently is let go, says only its row, and is followed again when opened", async () => {
    const { gateway, source, updates, follow } = started()
    const ids = ["c0", "c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8"]
    for (const id of ids) {
      gateway.rows.set(id, row(id, { running: true }))
      gateway.views.set(id, view(id))
    }
    gateway.views.set(
      "c0",
      view("c0", { messages: [running()], permissions: [permission()] }),
    )
    follow()
    await source.index()
    for (const id of ids.slice(0, 8)) await source.transcript(id)
    expect(updates).toContainEqual({
      kind: "session",
      session: expect.objectContaining({ id: "c0", status: "needs-you" }),
    })
    updates.length = 0
    await source.transcript("c8")
    await flush()
    expect(gateway.live("c0")).toBe(0)
    expect(gateway.count("unsubscribe")).toBe(1)
    expect(updates).toContainEqual({
      kind: "session",
      session: expect.objectContaining({ id: "c0", status: "running" }),
    })
    await source.transcript("c0")
    await flush()
    expect(subscribesOf(gateway, "c0")).toHaveLength(2)
    expect(gateway.live("c1")).toBe(0)
    expect(ids.filter((id) => gateway.live(id) === 1)).toHaveLength(8)
  })

  it("D7: the conversation kept following is passed over past the limit, and followed again at once if it had been let go", async () => {
    const { gateway, source, follow } = started()
    const ids = ["c0", "c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8", "c9"]
    for (const id of ids) {
      gateway.rows.set(id, row(id, { running: true }))
      gateway.views.set(id, view(id))
    }
    follow()
    await source.index()
    for (const id of ids.slice(0, 8)) await source.transcript(id)
    // c0, the oldest, is kept: c1 is let go in its place.
    source.keepFollowing("c0")
    await source.transcript("c8")
    await flush()
    expect(gateway.live("c0")).toBe(1)
    expect(gateway.live("c1")).toBe(0)
    // Kept no more, it is the oldest again and goes next.
    source.keepFollowing(null)
    await source.transcript("c9")
    await flush()
    expect(gateway.live("c0")).toBe(0)
    // Kept again after it was let go: followed again at once.
    source.keepFollowing("c0")
    await flush()
    expect(subscribesOf(gateway, "c0")).toHaveLength(2)
    expect(gateway.live("c0")).toBe(1)
    expect(ids.filter((id) => gateway.live(id) === 1)).toHaveLength(8)
  })

  it("a guest chat is published with its access and never listed, followed as the person's own, refused on its own clock without being taken out, closed when its share ends, and taken out when left out", async () => {
    const { gateway, source, follow, advance, updates } = started()
    gateway.rows.set("own", row("own"))
    gateway.views.set("own", view("own"))
    gateway.views.set("shared", view("shared"))
    follow()
    await source.index()
    const refusals: string[] = []
    source.onGuestRefused((id) => refusals.push(id))
    source.guests([{ conversationId: "shared", title: "Theirs", access: "comment" }])
    expect(updates).toContainEqual(
      expect.objectContaining({
        kind: "session",
        session: expect.objectContaining({
          id: "shared",
          title: "Theirs",
          access: "comment",
        }),
      }),
    )
    source.guests([
      {
        conversationId: "shared",
        title: "Theirs",
        access: "comment",
        channelId: "ch_led",
      },
    ])
    expect(updates.at(-1)).toMatchObject({
      kind: "session",
      session: { id: "shared", channelId: expect.stringContaining("ch_led") },
    })
    const transcript = await source.transcript("shared")
    expect(transcript.sessionId).toBe("shared")
    gateway.end("shared", { reason: "refused", code: "forbidden" })
    await flush()
    expect(refusals).toEqual(["shared"])
    await advance(timing.retryMs)
    expect(subscribesOf(gateway, "shared")).toHaveLength(2)
    gateway.end("shared", { reason: "refused", code: "conversation_not_found" })
    await flush()
    expect(refusals).toEqual(["shared", "shared"])
    expect(updates).not.toContainEqual(
      expect.objectContaining({ kind: "session-removed", sessionId: "shared" }),
    )
    await advance(timing.retryMs)
    expect(subscribesOf(gateway, "shared")).toHaveLength(2)
    await advance(timing.retryMs)
    expect(subscribesOf(gateway, "shared")).toHaveLength(3)
    source.guests([{ conversationId: "shared", title: "Theirs", access: "ended" }])
    await flush()
    expect(gateway.live("shared")).toBe(0)
    await expect(source.transcript("shared")).rejects.toMatchObject({
      reason: "unavailable",
    })
    source.guests([{ conversationId: "shared", title: "Theirs", access: "read" }])
    await flush()
    expect(gateway.live("shared")).toBe(1)
    source.guests([{ conversationId: "shared", title: "Theirs", access: "ended" }])
    await flush()
    expect(gateway.live("shared")).toBe(0)
    source.guests([])
    expect(updates).toContainEqual(
      expect.objectContaining({ kind: "session-removed", sessionId: "shared" }),
    )
    const index = await source.index()
    expect(index.sessions.map((session) => session.id)).not.toContain("shared")
  })

  it("a note in a guest chat is kept, never handed to the agent, sent again with its first identity when its answer was lost, and a refused one is told", async () => {
    const { gateway, source, follow } = started()
    gateway.views.set("shared", view("shared"))
    follow()
    await source.index()
    source.guests([{ conversationId: "shared", access: "comment" }])
    const refusals: unknown[] = []
    source.onGuestRefused((_id, refusal) => refusals.push(refusal))
    const addNote = vi
      .fn()
      .mockRejectedValueOnce(new CallFailed("conversation.message", "lost", "unknown"))
      .mockResolvedValueOnce({})
      .mockResolvedValueOnce({})
      .mockRejectedValueOnce(rpcCode("forbidden"))
    Object.assign(gateway.client.chat, { addNote })
    await expect(source.comment("shared", "a note")).rejects.toThrow()
    expect(addNote).toHaveBeenCalledWith(
      { conversationId: "shared", text: "a note", delivery: "record_only" },
      { requestId: expect.any(String), signal: expect.any(AbortSignal) },
    )
    await source.comment("shared", "a note")
    await source.comment("shared", "another")
    const [first, again, another] = addNote.mock.calls
    expect(again).toEqual(first)
    expect(another?.[1].requestId).not.toBe(first?.[1].requestId)
    await expect(source.comment("shared", "refused")).rejects.toThrow()
    await flush()
    expect(refusals).toHaveLength(2)
  })

  it("a note sent twice while the first is on its way is kept once", async () => {
    const { gateway, source, follow } = started()
    gateway.views.set("shared", view("shared"))
    follow()
    await source.index()
    source.guests([{ conversationId: "shared", access: "comment" }])
    const answer = deferred<object>()
    const addNote = vi.fn(() => answer.promise)
    Object.assign(gateway.client.chat, { addNote })
    const first = source.comment("shared", "a note")
    const second = source.comment("shared", "a note")
    answer.resolve({})
    await Promise.all([first, second])
    expect(addNote).toHaveBeenCalledTimes(1)
    await source.comment("shared", "a note")
    expect(addNote).toHaveBeenCalledTimes(2)
  })

  it("D23, D25: a conversation let go while its open is on its way is subscribed again only after that open is closed, and so is the one that took its place", async () => {
    const { gateway, source, follow } = started()
    const ids = ["c0", "c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8"]
    for (const id of ids) {
      gateway.rows.set(id, row(id))
      gateway.views.set(id, view(id))
    }
    follow()
    await source.index()
    const held = deferred<void>()
    gateway.once("subscribe", (normal) => held.promise.then(normal))
    const first = source.transcript("c0").catch((error: unknown) => error)
    for (const id of ids.slice(1, 8)) await source.transcript(id)
    // Past the limit: c0, still opening, is let go. The gateway counts it
    // until it is answered and closed, so c8 waits for that (D25).
    const eighth = source.transcript("c8")
    expect(await first).toMatchObject({ reason: "unavailable" })
    await flush()
    expect(subscribesOf(gateway, "c8")).toHaveLength(0)
    // Opened again (c1, answered, is let go and closed at once).
    const again = source.transcript("c0")
    await flush()
    expect(subscribesOf(gateway, "c0")).toHaveLength(1)
    // The first open is answered and closed; its close is held.
    const closing = deferred<void>()
    gateway.once("unsubscribe", (normal) => closing.promise.then(normal))
    const before = gateway.count("unsubscribe")
    held.resolve()
    await flush()
    expect(gateway.count("unsubscribe")).toBe(before + 1)
    expect(subscribesOf(gateway, "c0")).toHaveLength(1)
    expect(subscribesOf(gateway, "c8")).toHaveLength(0)
    closing.resolve()
    await again
    await eighth
    await flush()
    expect(subscribesOf(gateway, "c0")).toHaveLength(2)
    expect(subscribesOf(gateway, "c8")).toHaveLength(1)
    expect(gateway.live("c0")).toBe(1)
    expect(gateway.live("c8")).toBe(1)
  })

  it("D24: the last listener leaving while the list and a conversation are opening, then one back before they are answered, opens both again once the old opens are closed", async () => {
    const { gateway, source, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    const listHeld = deferred<void>()
    const viewHeld = deferred<void>()
    gateway.once("followList", (normal) => listHeld.promise.then(normal))
    gateway.once("subscribe", (normal) => viewHeld.promise.then(normal))
    const stop = follow()
    const shown = source.transcript(conversationA)
    await flush()
    expect(gateway.count("followList")).toBe(1)
    expect(subscribesOf(gateway, conversationA)).toHaveLength(1)
    // Mounted, unmounted and mounted again, as StrictMode does.
    stop()
    follow()
    await flush()
    expect(gateway.followedLists()).toBe(1)
    expect(subscribesOf(gateway, conversationA)).toHaveLength(1)
    listHeld.resolve()
    viewHeld.resolve()
    await flush()
    expect(gateway.count("unsubscribe")).toBe(1)
    expect(gateway.count("followAgents")).toBe(2)
    expect(gateway.followedAgents()).toBe(1)
    expect(gateway.count("followList")).toBe(2)
    expect(subscribesOf(gateway, conversationA)).toHaveLength(2)
    expect(gateway.followedLists()).toBe(1)
    expect(gateway.live(conversationA)).toBe(1)
    expect((await shown).sessionId).toBe(conversationA)
    expect((await source.index()).sessions.map((session) => session.id)).toEqual([
      conversationA,
    ])
  })

  it("D13: a subscription answered after its session was taken out is closed unused, and its frame applies nothing", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    follow()
    await source.index()
    const held = deferred<void>()
    gateway.once("subscribe", (normal) => held.promise.then(normal))
    const shown = source.transcript(conversationA).catch((error: unknown) => error)
    await flush()
    await source.archive(conversationA, "person")
    expect(await shown).toMatchObject({ reason: "unknown-session" })
    held.resolve()
    await flush()
    expect(gateway.count("unsubscribe")).toBe(1)
    expect(gateway.live(conversationA)).toBe(0)
    expect(transcriptsOf(updates, conversationA)).toEqual([])
  })

  it("D14: a conversation opened, sent to by an app and restored at once is subscribed once", async () => {
    const { gateway, source, follow } = started()
    gateway.views.set(conversationA, view(conversationA))
    const shown = source.transcript(conversationA)
    const called = source.appCall(conversationA, () => Promise.resolve("done"))
    follow()
    await Promise.all([shown, called])
    await flush()
    expect(gateway.count("subscribe")).toBe(1)
  })
})

describe("every call settles on its own timer (C4)", () => {
  it("an index, a transcript, a send and an archive that get no answer settle unavailable", async () => {
    const { gateway, source, advance } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    gateway.views.set(conversationB, view(conversationB))
    await source.transcript(conversationA)
    for (const method of ["followList", "subscribe", "send", "archive"] as const)
      gateway.once(method, () => new Promise(() => {}))
    const calls = [
      source.index(),
      source.transcript(conversationB),
      source.send({
        sessionId: conversationA,
        messageId: "m",
        text: "hi",
        model,
        initiator: "person",
      }),
      source.archive(conversationA, "person"),
    ].map((call) => call.catch((error: unknown) => error))
    await advance(timing.callMs)
    for (const settled of await Promise.all(calls))
      expect(settled).toMatchObject({ reason: "unavailable" })
  })

  it("a connection that never comes settles unavailable, and is tried again next time", async () => {
    const gateway = fakeGateway()
    let attempts = 0
    const { source, advance } = started(gateway, () => {
      attempts++
      return attempts === 1 ? new Promise(() => {}) : Promise.resolve(gateway.client)
    })
    const first = source.index().catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await first).toBeInstanceOf(WorkspaceSourceError)
    // Given up, not waited on: the next call makes a new attempt, which connects.
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
  })

  it("a client that connects after its attempt was given up is closed unused", async () => {
    const late = fakeGateway()
    const arriving = deferred<FakeGateway["client"]>()
    const { source, advance } = started(late, () => arriving.promise)
    const first = source.index().catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await first).toMatchObject({ reason: "unavailable" })
    arriving.resolve(late.client)
    await flush()
    expect(late.closed()).toBe(true)
    expect(late.count("followList")).toBe(0)
  })

  it("a connection that fails is unavailable, and the next call connects again", async () => {
    const gateway = fakeGateway()
    const warn = quiet()
    let attempts = 0
    const { source } = started(gateway, () => {
      attempts++
      return attempts === 1
        ? Promise.reject(new Error("refused"))
        : Promise.resolve(gateway.client)
    })
    await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
    warn.mockRestore()
  })
})

describe("a connection that could not be made says why (#419)", () => {
  it.each(["rejected", "expired", "submitted"] as const)(
    "[MODEL-080|test|answer-admission-unknown] preserves dispatch certainty when the connection is %s",
    async (phase) => {
      const warn = quiet()
      const gateway = fakeGateway()
      const connection = deferred<typeof gateway.client>()
      const { source, advance } = started(gateway, () => connection.promise)
      const held = deferred<unknown>()
      gateway.once("send", () => held.promise)
      const result = source
        .send({
          sessionId: conversationS,
          messageId: "m",
          expectedAskId: "a".repeat(32),
          text: "Hello",
          model,
          initiator: "person",
        })
        .catch((error: unknown) => error)
      await flush()
      if (phase === "rejected") connection.reject(new Error("offline"))
      if (phase === "submitted") connection.resolve(gateway.client)
      await flush()
      await advance(timing.callMs)
      const error = await result
      if (phase === "expired") connection.resolve(gateway.client)
      await flush()
      warn.mockRestore()
      expect(gateway.count("send")).toBe(phase === "submitted" ? 1 : 0)
      expect(error).toMatchObject({ reason: "unavailable" })
      if (phase === "submitted") expect(error).not.toMatchObject({ uncertain: false })
      else expect(error).toMatchObject({ uncertain: false })
      source.dispose()
    },
  )

  const failing = (error: unknown) => started(fakeGateway(), () => Promise.reject(error))
  const unauthorized = new NessaRpcError("unauthorized", "message text nobody parses")

  it("S2: no credential to present is unavailable: a configuration fault, not a sign-in", async () => {
    const warn = quiet()
    const { source } = failing(new NessaCredentialUnavailableError())
    await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
    warn.mockRestore()
  })

  it("S3: a credential the gateway refused is signed out, at the handshake or the probe", async () => {
    const warn = quiet()
    for (const error of [
      unauthorized,
      new NessaConnectionClosedError(4001, ""),
      new SessionHealthError("probe", unauthorized),
    ])
      await expect(failing(error).source.index()).rejects.toMatchObject({
        reason: "signed-out",
      })
    warn.mockRestore()
  })

  it("S4: anything else — a host's sentence, a probe with no answer — is unavailable", async () => {
    const warn = quiet()
    for (const error of [
      new Error("The local server isn't ready yet"),
      new SessionHealthError("probe", new NessaConnectionClosedError(1006, "")),
      new SessionHealthError("probe", new RetryableConnectError("offline")),
    ])
      await expect(failing(error).source.index()).rejects.toMatchObject({
        reason: "unavailable",
      })
    warn.mockRestore()
  })

  it("a socket that never opens says the server is not answering", async () => {
    const warn = quiet()
    for (const error of [
      new RetryableConnectError("offline"),
      new NessaConnectionClosedError(1006, ""),
    ])
      await expect(failing(error).source.index()).rejects.toMatchObject({
        reason: "not-listening",
      })
    warn.mockRestore()
  })

  it("a typed host refusal names why the window has no server", async () => {
    const warn = quiet()
    await expect(
      failing(new HostRefusalError("not-provisioned")).source.index(),
    ).rejects.toMatchObject({ reason: "not-started" })
    await expect(
      failing(new HostRefusalError("not-ready")).source.index(),
    ).rejects.toMatchObject({
      reason: "not-ready",
    })
    await expect(
      failing(new HostRefusalError("still-starting")).source.index(),
    ).rejects.toMatchObject({ reason: "still-starting" })
    await expect(
      failing(
        new HostRefusalError("wrong-stage", { bundle: "dev", requested: "prod" }),
      ).source.index(),
    ).rejects.toMatchObject({
      reason: "wrong-stage",
      stages: { bundle: "dev", requested: "prod" },
    })
    warn.mockRestore()
  })

  it("S5: a refusal that comes after the call budget changes nothing, and the next call asks again", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    const late = deferred<FakeGateway["client"]>()
    let attempts = 0
    const { source, advance } = started(gateway, () =>
      ++attempts === 1 ? late.promise : Promise.resolve(gateway.client),
    )
    const first = source.index().catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await first).toMatchObject({ reason: "unavailable" })
    late.reject(unauthorized)
    await flush()
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
    warn.mockRestore()
  })

  it("S6: every call sharing one attempt hears the same reason", async () => {
    const warn = quiet()
    const refusing = deferred<FakeGateway["client"]>()
    let attempts = 0
    const { source } = started(fakeGateway(), () => {
      attempts++
      return refusing.promise
    })
    const calls = [
      source.index(),
      source.transcript(conversationA),
      source.connected(),
    ].map((call) => call.catch((error: unknown) => error))
    refusing.reject(unauthorized)
    for (const settled of await Promise.all(calls))
      expect(settled).toMatchObject({ reason: "signed-out" })
    expect(attempts).toBe(1)
    warn.mockRestore()
  })

  it("S7: a message whose connection is refused is not sent, is refused, and says signed out", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    let attempts = 0
    const { source } = started(gateway, () =>
      ++attempts === 1 ? Promise.resolve(gateway.client) : Promise.reject(unauthorized),
    )
    gateway.agentsCatalog = fixtureListing
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(
      conversationA,
      view(conversationA, {
        model: model.modelId,
        runtime: runtime(model.modelId, "claude"),
      }),
    )
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    await flush()
    // Gone for good; the next call connects again, and is refused.
    gateway.setState({
      status: "closed",
      error: new NessaConnectionClosedError(4001, ""),
    })
    const outcome = await store.dispatch(
      sendMessage({ sessionId: conversationA, text: "Hello there", initiator: "person" }),
    )
    expect(outcome).toBe("refused")
    expect(gateway.count("send")).toBe(0)
    expect(store.getState().workspace.outbox[conversationA]?.[0]?.delivery).toMatchObject(
      {
        state: "failed",
        reason: "signed-out",
        model: store.getState().workspace.sessions[conversationA]?.model,
      },
    )
    warn.mockRestore()
  })

  it("S8: an index that cannot be read says signed out, and Try Again reads it again", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    let refuse = true
    const { source } = started(gateway, () =>
      refuse ? Promise.reject(unauthorized) : Promise.resolve(gateway.client),
    )
    gateway.rows.set(conversationA, row(conversationA))
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    expect(store.getState().workspace).toMatchObject({
      status: "failed",
      failure: "signed-out",
    })
    refuse = false
    await store.dispatch(loadWorkspace())
    expect(store.getState().workspace.status).toBe("ready")
    expect(Object.keys(store.getState().workspace.sessions)).toEqual([conversationA])
    warn.mockRestore()
  })

  it("S9: an index that failed is a gap: the retry clock's connect opens the workspace", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    let refuse = true
    const { source, advance } = started(gateway, () =>
      refuse
        ? Promise.reject(new NessaConnectionClosedError(1006, ""))
        : Promise.resolve(gateway.client),
    )
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    const store = testStore(source)
    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    expect(store.getState().workspace).toMatchObject({
      status: "failed",
      failure: "not-listening",
    })
    refuse = false
    await advance(timing.retryMs - 1)
    expect(store.getState().workspace.status).toBe("failed")
    await advance(1)
    await flush()
    expect(store.getState().workspace.status).toBe("ready")
    expect(Object.keys(store.getState().workspace.sessions)).toEqual([conversationA])
    warn.mockRestore()
  })

  /** A source whose first connect succeeds, and every later one is refused as signed out. */
  function signedOutAfterFirst() {
    const gateway = fakeGateway()
    let attempts = 0
    const started_ = started(gateway, () =>
      ++attempts === 1 ? Promise.resolve(gateway.client) : Promise.reject(unauthorized),
    )
    return { ...started_, attempts: () => attempts }
  }

  it("S7: an answer whose connection is refused is not sent, and says signed out", async () => {
    const warn = quiet()
    const { gateway, source } = signedOutAfterFirst()
    gateway.views.set(
      conversationA,
      view(conversationA, { messages: [running()], permissions: [permission()] }),
    )
    await source.transcript(conversationA)
    gateway.setState({
      status: "closed",
      error: new NessaConnectionClosedError(4001, ""),
    })
    await expect(
      source.approve(
        conversationA,
        approvalId(reviewEntry(permission())),
        "once",
        "person",
        "opt-a",
      ),
    ).rejects.toMatchObject({ reason: "signed-out" })
    expect(gateway.count("answer")).toBe(0)
    warn.mockRestore()
  })

  it("S7: an archive whose connection is refused is not sent, and says signed out", async () => {
    const warn = quiet()
    const { gateway, source } = signedOutAfterFirst()
    gateway.rows.set(conversationA, row(conversationA))
    await source.index()
    gateway.setState({
      status: "closed",
      error: new NessaConnectionClosedError(4001, ""),
    })
    await expect(source.archive(conversationA, "person")).rejects.toMatchObject({
      reason: "signed-out",
    })
    expect(gateway.count("archive")).toBe(0)
    warn.mockRestore()
  })

  /** Connect attempts, counted, refused while `refuse` says so. */
  function counted(gateway = fakeGateway()) {
    const state = { attempts: 0, refuse: true }
    const started_ = started(gateway, () => {
      state.attempts++
      return state.refuse ? Promise.reject(unauthorized) : Promise.resolve(gateway.client)
    })
    return { ...started_, state }
  }

  it("S10: after a failed connect the subscriptions connect again only once the retry wait has passed", async () => {
    const warn = quiet()
    const { source, follow, advance, state } = counted()
    follow()
    await source.index().catch(() => undefined)
    expect(state.attempts).toBe(1)
    await advance(timing.retryMs - 1)
    expect(state.attempts).toBe(1)
    await advance(1)
    expect(state.attempts).toBe(2)
    await advance(timing.retryMs)
    expect(state.attempts).toBe(3)
    warn.mockRestore()
  })

  it("S12: a person's call connects at once while the subscriptions wait, and its failure starts the wait again", async () => {
    const warn = quiet()
    const { source, follow, advance, state } = counted()
    follow()
    await source.index().catch(() => undefined)
    await advance(timing.retryMs / 2)
    await expect(source.index()).rejects.toMatchObject({ reason: "signed-out" })
    expect(state.attempts).toBe(2)
    // The clock's turn comes inside the person's wait: it connects nothing.
    await advance(timing.retryMs / 2)
    expect(state.attempts).toBe(2)
    await advance(timing.retryMs)
    expect(state.attempts).toBe(3)
    warn.mockRestore()
  })

  it("S12: a connect that succeeds ends the wait", async () => {
    const warn = quiet()
    const { gateway, source, follow, advance, state } = counted()
    follow()
    await source.index().catch(() => undefined)
    state.refuse = false
    await source.index()
    state.refuse = true
    gateway.setState({
      status: "closed",
      error: new NessaConnectionClosedError(1006, ""),
    })
    // No wait is left over: the clock's next turn connects.
    await advance(timing.retryMs)
    expect(state.attempts).toBe(3)
    warn.mockRestore()
  })

  it("S14: an MCP App's call while waiting is refused without connecting, and the wait is unchanged", async () => {
    const warn = quiet()
    const { source, follow, advance, state } = counted()
    follow()
    await source.index().catch(() => undefined)
    await advance(timing.retryMs / 2)
    for (let call = 0; call < 3; call++)
      await expect(source.connected()).rejects.toMatchObject({ reason: "unavailable" })
    expect(state.attempts).toBe(1)
    await advance(timing.retryMs / 2)
    expect(state.attempts).toBe(2)
    warn.mockRestore()
  })

  it("S17: a connect that outlasts the call budget starts the wait", async () => {
    const state = { attempts: 0 }
    const { source, follow, advance } = started(fakeGateway(), () => {
      state.attempts++
      return new Promise<FakeGateway["client"]>(() => {})
    })
    follow()
    const first = source.index().catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await first).toMatchObject({ reason: "unavailable" })
    // The index joined the subscriptions' one attempt; then the wait.
    expect(state.attempts).toBe(1)
    await advance(timing.retryMs - 1)
    expect(state.attempts).toBe(1)
    await advance(1)
    expect(state.attempts).toBe(2)
  })

  it("S18: while the source waits, apps and the retry clock join a person's connect on its way", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    let attempts = 0
    const pending = deferred<FakeGateway["client"]>()
    const { source, follow, advance } = started(gateway, () => {
      attempts++
      return attempts === 1 ? Promise.reject(unauthorized) : pending.promise
    })
    follow()
    await source.index().catch(() => undefined)
    const person = source.index()
    await flush()
    expect(attempts).toBe(2)
    const app = source.connected()
    await advance(timing.retryMs * 2)
    pending.resolve(gateway.client)
    await expect(app).resolves.toBe(gateway.client)
    await expect(person).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
    warn.mockRestore()
  })

  /**
   * A client whose handshake finished and whose connection is already closed.
   * `onConnectionStateChange` does not replay that close: the fake, like the
   * real client, only reports a later transition.
   */
  function closedClient(error: Error) {
    const gateway = fakeGateway()
    gateway.setState({ status: "closed", error })
    return gateway
  }

  it("S19: a client closed before adoption is not kept, and the next call connects", async () => {
    const warn = quiet()
    const dead = closedClient(new NessaConnectionClosedError(1006, ""))
    const live = fakeGateway()
    let attempts = 0
    const { source } = started(live, () => {
      attempts++
      return attempts === 1 ? Promise.resolve(dead.client) : Promise.resolve(live.client)
    })
    await expect(source.index()).rejects.toMatchObject({ reason: "not-listening" })
    expect(dead.closed()).toBe(true)
    expect(dead.count("followList")).toBe(0)
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
    expect(live.count("followList")).toBe(1)
    warn.mockRestore()
  })

  it("S19: a credential revoked before adoption is signed out, and the background wait still holds", async () => {
    const warn = quiet()
    const dead = closedClient(new NessaConnectionClosedError(4002, ""))
    const live = fakeGateway()
    let attempts = 0
    const { source, follow, advance } = started(live, () => {
      attempts++
      return attempts === 1 ? Promise.resolve(dead.client) : Promise.resolve(live.client)
    })
    follow()
    await expect(source.index()).rejects.toMatchObject({ reason: "signed-out" })
    expect(dead.closed()).toBe(true)
    expect(dead.count("followList")).toBe(0)
    expect(attempts).toBe(1)
    // The failed attempt starts the same wait as any refused connect.
    await advance(timing.retryMs - 1)
    expect(attempts).toBe(1)
    await expect(source.connected()).rejects.toMatchObject({ reason: "unavailable" })
    expect(attempts).toBe(1)
    // A person's call does not wait out that budget.
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
    expect(live.count("followList")).toBe(1)
    warn.mockRestore()
  })

  it("S19: a client that closes while adoption subscribes is refused as signed out", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    const revoked = new NessaConnectionClosedError(4002, "")
    const inner = gateway.client
    const client = {
      chat: inner.chat,
      subscriptions: inner.subscriptions,
      conversationList: inner.conversationList,
      get connectionState() {
        return inner.connectionState
      },
      onConnectionStateChange(
        handler: (state: FakeGateway["client"]["connectionState"]) => void,
      ) {
        const off = inner.onConnectionStateChange(handler)
        // The close is reported before `current` can see it.
        gateway.setState({ status: "closed", error: revoked })
        return off
      },
      on: inner.on,
      close() {
        inner.close()
      },
    }
    const live = fakeGateway()
    let attempts = 0
    const { source } = started(live, () => {
      attempts++
      return attempts === 1
        ? Promise.resolve(client as FakeGateway["client"])
        : Promise.resolve(live.client)
    })
    await expect(source.index()).rejects.toMatchObject({ reason: "signed-out" })
    expect(gateway.closed()).toBe(true)
    expect(gateway.count("followList")).toBe(0)
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
    warn.mockRestore()
  })

  const waitingReview = (permissionId: string) => ({
    conversationId: "conversation-1",
    executionId: "execution-1",
    permissionId,
    tool: "Bash",
  })

  it("a connection that is not up clears waiting-review notices", async () => {
    const waiting: (readonly { conversationId: string }[])[] = []
    const gateway = fakeGateway()
    const { clock } = manualClock()
    const source = gatewaySource({
      connect: () => Promise.resolve(gateway.client),
      clock,
      timing,
      onReviewWaiting: (reviews) => waiting.push(reviews),
    })
    await source.index()
    expect(waiting).toEqual([])
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    expect(waiting).toEqual([[]])
    gateway.setState({
      status: "connected",
    })
    expect(waiting).toEqual([[]])
    gateway.setState({
      status: "closed",
      error: new NessaConnectionClosedError(1006, ""),
    })
    expect(waiting).toEqual([[], []])
  })

  it("a reconnect does not put back the reviews from before it went down", async () => {
    const waiting: (readonly { permissionId: string }[])[] = []
    const gateway = fakeGateway()
    const { clock } = manualClock()
    const source = gatewaySource({
      connect: () => Promise.resolve(gateway.client),
      clock,
      timing,
      onReviewWaiting: (reviews) => waiting.push(reviews),
    })
    await source.index()
    const pending = waitingReview("permission-1")
    gateway.publishEvent("permission.reviewWaiting", { reviews: [pending] })
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    // It may have been answered elsewhere meanwhile: only the new socket's
    // own set, which the client hands over, says what still waits.
    gateway.setState({ status: "connected" })
    await settle()
    expect(waiting).toEqual([[pending], []])
  })

  it("a snapshot applied after the clear replaces the retained reviews", async () => {
    const waiting: (readonly { permissionId: string }[])[] = []
    const gateway = fakeGateway()
    const { clock } = manualClock()
    const source = gatewaySource({
      connect: () => Promise.resolve(gateway.client),
      clock,
      timing,
      onReviewWaiting: (reviews) => waiting.push(reviews),
    })
    await source.index()
    const pending = waitingReview("permission-1")
    const newer = waitingReview("permission-2")
    gateway.publishEvent("permission.reviewWaiting", { reviews: [pending] })
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    gateway.publishEvent("permission.reviewWaiting", { reviews: [newer] })
    gateway.setState({ status: "connected" })
    expect(waiting).toEqual([[pending], [], [newer]])
  })

  it("a later client's first set reaches the window, though it came before the listener", async () => {
    const waiting: (readonly { permissionId: string }[])[] = []
    const first = fakeGateway()
    const second = fakeGateway()
    const newer = waitingReview("permission-2")
    const inner = second.client
    // As `NessaClient` does: the set the socket already received is handed
    // to a new listener after `on` returns.
    const handingOver = {
      chat: inner.chat,
      subscriptions: inner.subscriptions,
      conversationList: inner.conversationList,
      get connectionState() {
        return inner.connectionState
      },
      onConnectionStateChange: inner.onConnectionStateChange.bind(inner),
      on: ((event: string, handler: (payload: never) => void) => {
        const off = (inner.on as (e: string, h: (payload: never) => void) => () => void)(
          event,
          handler,
        )
        if (event === "permission.reviewWaiting")
          queueMicrotask(() =>
            (handler as (payload: unknown) => void)({ reviews: [newer] }),
          )
        return off
      }) as GatewayClient["on"],
      close: inner.close.bind(inner),
    }
    const clients = [first.client, handingOver]
    let attempts = 0
    const { clock } = manualClock()
    const source = gatewaySource({
      connect: () => {
        const client = clients[attempts]
        attempts += 1
        return Promise.resolve(client as FakeGateway["client"])
      },
      clock,
      timing,
      onReviewWaiting: (reviews) => waiting.push(reviews),
    })
    await source.index()
    const pending = waitingReview("permission-1")
    first.publishEvent("permission.reviewWaiting", { reviews: [pending] })
    first.setState({
      status: "closed",
      error: new NessaConnectionClosedError(1006, ""),
    })
    expect(waiting).toEqual([[pending], []])
    await source.index()
    await settle()
    expect(waiting).toEqual([[pending], [], [newer]])
    expect(attempts).toBe(2)
  })

  it("S19: a connect that is already closed after a live one is not kept", async () => {
    const warn = quiet()
    const first = fakeGateway()
    const dead = closedClient(new NessaConnectionClosedError(4002, ""))
    const live = fakeGateway()
    const clients = [first.client, dead.client, live.client]
    let attempts = 0
    const { source } = started(first, () => {
      const client = clients[attempts]
      attempts++
      return Promise.resolve(client!)
    })
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(first.count("followList")).toBe(1)
    first.setState({
      status: "closed",
      error: new NessaConnectionClosedError(1006, ""),
    })
    await expect(source.index()).rejects.toMatchObject({ reason: "signed-out" })
    expect(dead.closed()).toBe(true)
    expect(dead.count("followList")).toBe(0)
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(3)
    expect(live.count("followList")).toBe(1)
    warn.mockRestore()
  })

  it("a client that is reconnecting when adopted is kept until that connection closes", async () => {
    const recovering = fakeGateway()
    recovering.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    const live = fakeGateway()
    let attempts = 0
    const { source } = started(live, () => {
      attempts++
      return attempts === 1
        ? Promise.resolve(recovering.client)
        : Promise.resolve(live.client)
    })
    const index = source.index()
    await flush()
    expect(recovering.count("followList")).toBe(0)
    recovering.setState({ status: "connected" })
    await expect(index).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(1)
    expect(recovering.closed()).toBe(false)
    expect(recovering.count("followList")).toBe(1)
    recovering.setState({
      status: "closed",
      error: new NessaConnectionClosedError(1006, ""),
    })
    await expect(source.index()).resolves.toMatchObject({ sessions: [] })
    expect(attempts).toBe(2)
    expect(live.count("followList")).toBe(1)
  })

  for (const [path, call] of [
    [
      "opening a session",
      (source: ReturnType<typeof started>["source"]) => source.transcript(conversationA),
    ],
    [
      "a send",
      (source: ReturnType<typeof started>["source"]) =>
        source.send({
          sessionId: conversationA,
          messageId: "m",
          text: "hi",
          model,
          initiator: "person",
        }),
    ],
    [
      "an archive",
      (source: ReturnType<typeof started>["source"]) =>
        source.archive(conversationA, "person"),
    ],
  ] as const)
    it(`S12: ${path} connects at once while the source waits`, async () => {
      const warn = quiet()
      const gateway = fakeGateway()
      gateway.rows.set(conversationA, row(conversationA))
      gateway.views.set(
        conversationA,
        view(conversationA, { messages: [running()], permissions: [permission()] }),
      )
      const { source, state } = counted(gateway)
      await source.index().catch(() => undefined)
      state.refuse = false
      await call(source).catch(() => undefined)
      expect(state.attempts).toBe(2)
      warn.mockRestore()
    })

  it("S12: an answer connects at once while the source waits", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    gateway.rows.set(conversationA, row(conversationA))
    const asked = permission()
    gateway.views.set(
      conversationA,
      view(conversationA, { messages: [running()], permissions: [asked] }),
    )
    const { source, state } = counted(gateway)
    // Read whole first: only a review the window was shown is answered.
    state.refuse = false
    await source.transcript(conversationA)
    await flush()
    expect(state.attempts).toBe(1)
    // Then the connection goes, and connecting again is refused: it waits.
    state.refuse = true
    gateway.setState({
      status: "closed",
      error: new NessaConnectionClosedError(1006, ""),
    })
    await source.index().catch(() => undefined)
    expect(state.attempts).toBe(2)
    // The gateway is back: the person's answer connects at once and is sent.
    state.refuse = false
    gateway.setState({ status: "connected" })
    await flush()
    expect(state.attempts).toBe(2)
    await source.approve(
      conversationA,
      approvalId(reviewEntry(asked)),
      "once",
      "person",
      "opt-a",
    )
    expect(state.attempts).toBe(3)
    expect(gateway.count("answer")).toBe(1)
    warn.mockRestore()
  })

  it("S15: a message's subscription uses the client held: after a close for good it connects nothing", async () => {
    const warn = quiet()
    const gateway = fakeGateway()
    const { source, state } = counted(gateway)
    state.refuse = false
    gateway.views.set(conversationA, view(conversationA))
    gateway.once("send", async (normal) => {
      const sent = await normal()
      state.refuse = true
      gateway.setState({
        status: "closed",
        error: new NessaConnectionClosedError(4001, ""),
      })
      return sent
    })
    await source.send({
      sessionId: conversationA,
      messageId: "m",
      text: "hi",
      model,
      initiator: "person",
    })
    await flush()
    expect(state.attempts).toBe(1)
    expect(gateway.count("subscribe")).toBe(0)
    warn.mockRestore()
  })

  it("S13: a connect that succeeds after dispose is closed unused, and its callers hear unavailable at once", async () => {
    const late = fakeGateway()
    const arriving = deferred<FakeGateway["client"]>()
    const { source } = started(late, () => arriving.promise)
    const index = source.index().catch((error: unknown) => error)
    await flush()
    source.dispose()
    arriving.resolve(late.client)
    await flush()
    expect(await index).toMatchObject({ reason: "unavailable" })
    expect(late.closed()).toBe(true)
    expect(late.count("followList")).toBe(0)
  })

  it("S13: a connect refused after dispose is unavailable, and nothing is said of it", async () => {
    const warn = quiet()
    const refusing = deferred<FakeGateway["client"]>()
    const { source } = started(fakeGateway(), () => refusing.promise)
    const index = source.index().catch((error: unknown) => error)
    await flush()
    source.dispose()
    refusing.reject(unauthorized)
    expect(await index).toMatchObject({ reason: "unavailable" })
    expect(warn).not.toHaveBeenCalled()
    warn.mockRestore()
  })
})

describe("CATALOG-020: the models the gateway lists, followed", () => {
  const catalogs = (updates: readonly WorkspaceUpdate[]) =>
    updates.flatMap((update) => (update.kind === "catalog" ? [update.catalog] : []))
  const listing = (
    snapshotId: number,
    extra: readonly string[] = [],
    epoch?: string,
  ) => ({
    ...fixtureListing,
    snapshotId,
    ...(epoch === undefined ? {} : { gatewayEpoch: epoch }),
    agents: fixtureListing.agents.map((entry) =>
      entry.agent === "claude"
        ? {
            ...entry,
            models: [
              ...entry.models,
              ...extra.map((modelId) => ({
                ...entry.models[0],
                modelId,
                displayName: modelId,
              })),
            ],
          }
        : entry,
    ),
  })
  const claudeModels = (updates: readonly WorkspaceUpdate[]) =>
    catalogs(updates)
      .at(-1)
      ?.agents.find((entry) => entry.agent === "claude")
      ?.models.map((model) => model.modelId)

  it("tells the window a new snapshot without a reload", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = listing(1)
    follow()
    await source.index()
    await flush()
    gateway.agentsCatalog = listing(2, ["claude-added"])
    await flush()
    expect(claudeModels(updates)).toContain("claude-added")
    expect(catalogs(updates).at(-1)?.snapshotId).toBe(2)
  })

  it("never goes back to an older snapshot of the same gateway", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = listing(3, ["claude-newer"])
    follow()
    await source.index()
    await flush()
    gateway.agentsCatalog = listing(2)
    await flush()
    expect(claudeModels(updates)).toContain("claude-newer")
    expect(catalogs(updates).map((catalog) => catalog.snapshotId)).not.toContain(2)
  })

  it("takes a restarted gateway's listing whatever its snapshot", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = listing(5, ["claude-before"])
    follow()
    await source.index()
    await flush()
    gateway.agentsCatalog = listing(1, [], "fedcba9876543210fedcba9876543210")
    await flush()
    expect(claudeModels(updates)).not.toContain("claude-before")
    expect(catalogs(updates).at(-1)?.gatewayEpoch).toBe(
      "fedcba9876543210fedcba9876543210",
    )
  })

  it("drops a one-time read that a pushed listing overtook", async () => {
    const { gateway, source, follow } = started()
    gateway.agentsCatalog = listing(1)
    const held = deferred<void>()
    const asked = listing(1)
    gateway.once("listAgents", () => held.promise.then(() => asked))
    follow()
    const index = source.index()
    await flush()
    gateway.agentsCatalog = { ...listing(1), defaultAgent: "codex" }
    await flush()
    held.resolve()
    expect((await index).channels[0].defaults?.model.provider).toBe("openai")
  })

  it("builds the channels from a listing pushed while they were read", async () => {
    const { gateway, source, follow } = started()
    gateway.agentsCatalog = listing(1)
    const held = deferred<void>()
    gateway.once("listChannels", () =>
      held.promise.then(() => ({ channels: [], complete: true })),
    )
    follow()
    const index = source.index()
    await flush()
    gateway.agentsCatalog = { ...listing(2), defaultAgent: "codex" }
    await flush()
    held.resolve()
    expect((await index).channels[0].defaults?.model.provider).toBe("openai")
  })

  it("says the index again when the agents' descriptions change, and not for the same ones", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = listing(1)
    follow()
    await source.index()
    await flush()
    const all = described as AgentsDescribeResult
    updates.length = 0
    learnAgents(all)
    expect(updates).toEqual([])
    learnAgents({ ...all, agents: all.agents.slice(1) })
    expect(updates.map((update) => update.kind)).toContain("resync")
    source.dispose()
    updates.length = 0
    learnAgents(all)
    expect(updates).toEqual([])
  })

  it("says nothing again for a listing it already holds", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = listing(1)
    follow()
    await source.index()
    await source.index()
    await flush()
    expect(catalogs(updates)).toHaveLength(1)
  })

  it("tells a listener that joins later the listing it holds", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = listing(4, ["claude-held"])
    await source.index()
    const heard: WorkspaceUpdate[] = []
    source.subscribe((update) => heard.push(update))
    expect(claudeModels(heard)).toContain("claude-held")
  })

  it("follows the agents again after the gateway let go, and after a refusal on the retry clock", async () => {
    quiet()
    const { gateway, source, updates, follow, advance } = started()
    gateway.agentsCatalog = listing(1)
    const stop = follow()
    await source.index()
    await flush()
    gateway.endAgents(true)
    await flush()
    expect(gateway.count("followAgents")).toBe(2)
    gateway.agentsCatalog = listing(2, ["claude-after"])
    await flush()
    expect(claudeModels(updates)).toContain("claude-after")
    gateway.endAgents(false)
    await flush()
    expect(gateway.followedAgents()).toBe(0)
    await advance(timing.retryMs)
    expect(gateway.followedAgents()).toBe(1)
    stop()
    await flush()
    expect(gateway.followedAgents()).toBe(0)
  })
})

describe("the connection", () => {
  it("C2, D5: a lost connection ends every subscription and nothing more; back, it resyncs once and opens each again from its cursor", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    follow()
    await source.index()
    await source.transcript(conversationA)
    gateway.publish(conversationA)
    await flush()
    updates.length = 0
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    await flush()
    expect(updates).toEqual([])
    expect(gateway.count("subscribe") + gateway.count("followList")).toBe(2)
    gateway.setState({ status: "connected" })
    expect(updates).toEqual([{ kind: "resync" }])
    await flush()
    expect(gateway.count("followList")).toBe(2)
    expect(subscribesOf(gateway, conversationA)).toEqual([
      {},
      { after: { incarnation: "history-1", position: "2" } },
    ])
    expect(kinds(updates)).toEqual(["resync"])
  })

  it("C3: a client closed for good is replaced on the next call, and that says resync", async () => {
    const gateway = fakeGateway()
    const next = fakeGateway()
    let attempts = 0
    const { source, updates, follow } = started(gateway, () =>
      Promise.resolve(++attempts === 1 ? gateway.client : next.client),
    )
    follow()
    await source.index()
    gateway.setState({ status: "closed", error: new Error("gone") })
    // The close drops the client and does not resync. The next client does.
    expect(told(updates)).toEqual([])
    await source.index()
    expect(attempts).toBe(2)
    expect(told(updates)).toEqual([{ kind: "resync" }])
    expect(next.count("followList")).toBe(1)
  })

  it("C3: after a close for good the retry clock connects the next client, which resyncs and follows again", async () => {
    const gateway = fakeGateway()
    const next = fakeGateway()
    let attempts = 0
    const { source, updates, follow, advance } = started(gateway, () =>
      Promise.resolve(++attempts === 1 ? gateway.client : next.client),
    )
    gateway.views.set(conversationA, view(conversationA))
    next.views.set(conversationA, view(conversationA))
    follow()
    await source.index()
    await source.transcript(conversationA)
    updates.length = 0
    gateway.setState({ status: "closed", error: new Error("gone") })
    await advance(timing.retryMs)
    expect(attempts).toBe(2)
    expect(kinds(updates)).toEqual(["resync"])
    expect(next.count("followList")).toBe(1)
    expect(subscribesOf(next, conversationA)).toEqual([
      { after: { incarnation: "history-1", position: "1" } },
    ])
  })

  it("C3, D22: dispose closes every subscription and the client, refuses later calls, and nothing applies after", async () => {
    const { gateway, source, updates, follow, advance } = started()
    follow()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    await source.index()
    await source.transcript(conversationA)
    source.dispose()
    await flush()
    expect(gateway.closed()).toBe(true)
    expect(gateway.count("unsubscribe")).toBe(1)
    expect(gateway.followedLists()).toBe(0)
    expect(gateway.followedAgents()).toBe(0)
    await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
    const said = updates.length
    gateway.views.set(conversationA, view(conversationA, { revision: "later" }))
    gateway.publish(conversationA)
    gateway.publishList()
    gateway.setState({ status: "connected" })
    await advance(timing.retryMs * 3)
    expect(updates).toHaveLength(said)
    expect(gateway.count("followList")).toBe(1)
  })

  it("C3: a call in flight when the source is disposed settles unavailable", async () => {
    const { gateway, source } = started()
    const held = deferred<void>()
    gateway.once("followList", (normal) => held.promise.then(normal))
    const index = source.index()
    await flush()
    source.dispose()
    held.resolve()
    await expect(index).rejects.toMatchObject({ reason: "unavailable" })
  })
})

describe("writes", () => {
  it("W1: a first message opens its conversation on the chosen agent and model, sends it under its id, then follows it", async () => {
    const { gateway, source } = started()
    await source.send({
      sessionId: conversationS,
      messageId: "m",
      text: "Hello",
      model: { provider: "openai", modelId: "gpt-5" },
      initiator: "person",
      start: { channelId: "gateway-conversations", title: "Hello" },
    })
    expect(gateway.calls).toEqual([
      {
        method: "create",
        args: [{ conversationId: conversationS, agent: "codex", model: "gpt-5" }],
      },
      {
        method: "send",
        args: [
          conversationS,
          "Hello",
          [],
          [],
          {
            executionId: "m",
            requestId: expect.any(String),
            expectedSelection: { agent: "codex", model: "gpt-5" },
          },
        ],
      },
      { method: "subscribe", args: [conversationS, {}] },
    ])
  })

  it("keeps the original ask on a steer and a queued submission", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationA, view(conversationA, { messages: [running()] }))
    await source.transcript(conversationA)
    const expectedAskId = "a".repeat(32)
    for (const queued of [false, true]) {
      await source.send({
        sessionId: conversationA,
        messageId: queued ? "later" : "now",
        model,
        initiator: "person",
        text: "Answer",
        expectedAskId,
        ...(queued ? { queued: true } : {}),
      })
    }
    const sent = gateway.calls.filter((call) => call.method === "send")
    expect(sent.map(({ args }) => args[4])).toMatchObject([
      { executionId: "now", expectedAskId, mode: "steering" },
      { executionId: "later", expectedAskId },
    ])
    expect(sent[1].args[4]).not.toHaveProperty("mode")
  })

  it("MIDTURN-002: a message typed while another waits is queued behind it, never steered ahead", async () => {
    const { gateway, source } = started()
    gateway.views.set(
      conversationA,
      view(conversationA, {
        messages: [running(), { ...running("waiting"), status: "queued" as const }],
      }),
    )
    await source.transcript(conversationA)
    await flush()
    await source.send({
      sessionId: conversationA,
      messageId: "later",
      text: "later",
      model,
      initiator: "person",
    })
    const sent = gateway.calls.filter((call) => call.method === "send")
    expect(sent.map((call) => call.args[4])).toEqual([
      {
        executionId: "later",
        requestId: expect.any(String),
        expectedSelection: { agent: "claude", model: model.modelId },
      },
    ])
  })

  it("MIDTURN-002: a message typed while the turn runs is sent into it; one typed while nothing runs is queued", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationA, view(conversationA, { messages: [running()] }))
    gateway.views.set(
      conversationB,
      view(conversationB, { messages: [{ ...running(), status: "completed" as const }] }),
    )
    await source.transcript(conversationA)
    await source.transcript(conversationB)
    await flush()
    for (const sessionId of [conversationA, conversationB])
      await source.send({
        sessionId,
        messageId: sessionId,
        text: "also",
        model,
        initiator: "person",
      })
    const sent = gateway.calls.filter((call) => call.method === "send")
    expect(sent.map((call) => call.args[4])).toEqual([
      {
        executionId: conversationA,
        requestId: expect.any(String),
        expectedSelection: { agent: "claude", model: model.modelId },
        mode: "steering",
      },
      {
        executionId: conversationB,
        requestId: expect.any(String),
        expectedSelection: { agent: "claude", model: model.modelId },
      },
    ])
  })

  it("W1: a first message's images go into its conversation before the message, which names what it holds", async () => {
    const { gateway, source } = started()
    const bytes = new Uint8Array([1, 2, 3])
    // Any URL the window can read the bytes back from; the window's own is an object URL.
    const url = `data:image/png;base64,${Buffer.from(bytes).toString("base64")}`
    await source.send({
      sessionId: conversationS,
      messageId: "m",
      text: "",
      images: [
        { id: "i", kind: "image", name: "shot.png", mimeType: "image/png", size: 3, url },
      ],
      model: { provider: "openai", modelId: "gpt-5" },
      initiator: "person",
      start: { channelId: "gateway-conversations", title: "Image" },
    })
    const digest = `sha256:${createHash("sha256").update(bytes).digest("hex")}`
    expect(gateway.calls.map((call) => call.method)).toEqual([
      "create",
      "attachmentBegin",
      "attachmentUpload",
      "send",
      "subscribe",
    ])
    expect(gateway.calls[1].args).toEqual([
      conversationS,
      { digest, mimeType: "image/png", size: 3 },
    ])
    expect(gateway.calls.find((call) => call.method === "send")?.args).toEqual([
      conversationS,
      "",
      [{ digest, mimeType: "image/png", size: 3 }],
      [],
      {
        executionId: "m",
        requestId: expect.any(String),
        expectedSelection: { agent: "codex", model: "gpt-5" },
      },
    ])
  })

  it("W1: a message's other files go into its conversation as uploads, named as the person sees them, beside its images", async () => {
    const { gateway, source } = started()
    const png = new Uint8Array([1, 2, 3])
    const pdf = new TextEncoder().encode("%PDF-1.7")
    const pngUrl = `data:image/png;base64,${Buffer.from(png).toString("base64")}`
    const pdfUrl = `data:application/pdf;base64,${Buffer.from(pdf).toString("base64")}`
    await source.send({
      sessionId: conversationS,
      messageId: "m",
      text: "Read these",
      images: [
        {
          id: "f",
          kind: "file",
          name: "plan.pdf",
          mimeType: "application/pdf",
          size: pdf.length,
          url: pdfUrl,
        },
        {
          id: "i",
          kind: "image",
          name: "shot.png",
          mimeType: "image/png",
          size: 3,
          url: pngUrl,
        },
      ],
      model: { provider: "openai", modelId: "gpt-5" },
      initiator: "person",
      start: { channelId: "gateway-conversations", title: "Read these" },
    })
    const digest = (bytes: Uint8Array) =>
      `sha256:${createHash("sha256").update(bytes).digest("hex")}`
    expect(gateway.calls.map((call) => call.method)).toEqual([
      "create",
      "attachmentBegin",
      "attachmentUpload",
      "attachmentBegin",
      "attachmentUpload",
      "send",
      "subscribe",
    ])
    expect(gateway.calls[3].args).toEqual([
      conversationS,
      { digest: digest(pdf), mimeType: "application/pdf", size: pdf.length },
    ])
    expect(gateway.calls.find((call) => call.method === "send")?.args).toEqual([
      conversationS,
      "Read these",
      [{ digest: digest(png), mimeType: "image/png", size: 3 }],
      [],
      {
        executionId: "m",
        requestId: expect.any(String),
        expectedSelection: { agent: "codex", model: "gpt-5" },
        uploads: [
          {
            digest: digest(pdf),
            mimeType: "application/pdf",
            size: pdf.length,
            name: "plan.pdf",
          },
        ],
      },
    ])
  })

  it("W1: an image the gateway refuses refuses the message, in the upload's words, and sends nothing", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationS, view(conversationS))
    gateway.once("attachmentBegin", () =>
      Promise.reject(
        new NessaRpcError("image_input_unsupported", "This model takes no images"),
      ),
    )
    const url = "data:image/png;base64,AQ=="
    await expect(
      source.send({
        sessionId: conversationS,
        messageId: "m",
        text: "Look",
        images: [
          {
            id: "i",
            kind: "image",
            name: "shot.png",
            mimeType: "image/png",
            size: 1,
            url,
          },
        ],
        model,
        initiator: "person",
      }),
    ).rejects.toMatchObject({
      reason: "not-supported",
      diagnostic: {
        message: "This agent's model doesn't take images.",
        code: "image-input-unsupported",
      },
    })
    expect(gateway.count("send")).toBe(0)
  })

  it("W1: an image for a conversation the gateway does not hold ends as the session gone", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationS, view(conversationS))
    gateway.once("attachmentBegin", () =>
      Promise.reject(new NessaRpcError("conversation_not_found", "No such conversation")),
    )
    const url = "data:image/png;base64,AQ=="
    await expect(
      source.send({
        sessionId: conversationS,
        messageId: "m",
        text: "Look",
        images: [
          {
            id: "i",
            kind: "image",
            name: "shot.png",
            mimeType: "image/png",
            size: 1,
            url,
          },
        ],
        model,
        initiator: "person",
      }),
    ).rejects.toMatchObject({ reason: "unknown-session" })
    expect(gateway.count("send")).toBe(0)
  })

  it("W1: a first message in a channel of the person's opens its conversation there", async () => {
    const { gateway, source } = started()
    await gateway.createChannel({
      requestId: "made",
      name: "design-review",
      agent: "codex",
      model: "gpt-5",
    })
    const channelId = gateway.channels[0].channel.channelId
    await source.send({
      sessionId: conversationS,
      messageId: "m",
      text: "Hello",
      model: { provider: "openai", modelId: "gpt-5" },
      initiator: "person",
      start: { channelId, title: "Hello" },
    })
    expect(gateway.calls.find((call) => call.method === "create")?.args).toEqual([
      { conversationId: conversationS, agent: "codex", model: "gpt-5", channelId },
    ])
  })

  it("W1: a first message on a cloud machine is followed while its creation waits, so each setup step can be said", async () => {
    const { gateway, source, updates, follow, advance } = started()
    follow()
    await gateway.createChannel({
      requestId: "made",
      name: "cloud",
      agent: "codex",
      model: "gpt-5",
    })
    const channelId = gateway.channels[0].channel.channelId
    const made = deferred<unknown>()
    gateway.once("create", () => made.promise)
    const sent = source.send({
      sessionId: conversationS,
      messageId: "m",
      text: "Hello",
      model: { provider: "openai", modelId: "gpt-5" },
      initiator: "person",
      start: { channelId, title: "Hello" },
    })
    await advance(timing.retryMs)
    // Asked before its record was written: not there yet, and not gone.
    expect(subscribesOf(gateway, conversationS)).toHaveLength(1)
    expect(
      updates.some(
        (update) =>
          update.kind === "session-removed" && update.sessionId === conversationS,
      ),
    ).toBe(false)
    // Written: the next try follows it while the machine is still being made.
    gateway.views.set(conversationS, view(conversationS))
    await advance(timing.retryMs)
    expect(subscribesOf(gateway, conversationS)).toHaveLength(2)
    expect(transcriptsOf(updates, conversationS).length).toBeGreaterThan(0)
    expect(gateway.count("send")).toBe(0)
    made.resolve({ conversationId: conversationS })
    await advance(0)
    await sent
    expect(gateway.count("send")).toBe(1)
  })

  it("W1: a first message whose creation failed after it was followed keeps its session, to send again", async () => {
    const { gateway, source, updates, follow, advance } = started()
    follow()
    await gateway.createChannel({
      requestId: "made",
      name: "cloud",
      agent: "codex",
      model: "gpt-5",
    })
    const channelId = gateway.channels[0].channel.channelId
    const made = deferred<unknown>()
    gateway.once("create", () => made.promise)
    const sent = source.send({
      sessionId: conversationS,
      messageId: "m",
      text: "Hello",
      model: { provider: "openai", modelId: "gpt-5" },
      initiator: "person",
      start: { channelId, title: "Hello" },
    })
    await advance(timing.retryMs)
    expect(subscribesOf(gateway, conversationS)).toHaveLength(1)
    made.reject(rpcCode("environment_unavailable"))
    await expect(sent).rejects.toBeDefined()
    await advance(timing.retryMs * 3)
    expect(
      updates.some(
        (update) =>
          update.kind === "session-removed" && update.sessionId === conversationS,
      ),
    ).toBe(false)
    // Let go: not asked for again on every retry.
    const asked = subscribesOf(gateway, conversationS).length
    await advance(timing.retryMs * 3)
    expect(subscribesOf(gateway, conversationS)).toHaveLength(asked)
  })

  it("W2: a message sent again goes under its turn's id, so the gateway takes it once, as a command of its own", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationS, view(conversationS))
    const message = {
      sessionId: conversationS,
      messageId: "m",
      text: "Hello",
      model,
      initiator: "person" as const,
    }
    gateway.once("send", () => Promise.reject(new NessaConnectionClosedError(1006, "")))
    await expect(source.send(message)).rejects.toMatchObject({ reason: "unavailable" })
    await source.send(message)
    // A later message sends no create: the gateway resolves the conversation itself.
    expect(gateway.count("create")).toBe(0)
    const sends = gateway.calls.filter((call) => call.method === "send")
    const ids = sends.map(
      (call) => call.args[4] as { executionId: string; requestId: string },
    )
    expect(ids.map((sent) => sent.executionId)).toEqual(["m", "m"])
    // A command whose answer was lost reads as unresolved for good, and one
    // refused keeps its refusal: under the same request it could never send.
    expect(ids[0]!.requestId).not.toBe(ids[1]!.requestId)
  })

  it("W3, D12: approving once answers the option the gateway says allows, asks for no read, and the next frame says the conversation", async () => {
    const { gateway, source, updates, follow } = started()
    const asked = permission()
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await source.transcript(conversationA)
    follow()
    await flush()
    await source.approve(
      conversationA,
      approvalId(reviewEntry(asked)),
      "once",
      "person",
      "opt-a",
    )
    expect(gateway.calls.find((call) => call.method === "answer")?.args).toEqual([
      {
        review: reviewEntry(asked).review,
        conversationId: conversationA,
        executionId: "turn",
        permissionId: "p1",
      },
      "opt-a",
    ])
    expect(gateway.count("subscribe")).toBe(1)
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "2", messages: [running()] }),
    )
    gateway.publish(conversationA)
    await flush()
    // Its first count listed the review loading, its second showed it read.
    expect(updates).toContainEqual({
      kind: "transcript",
      transcript: expect.objectContaining({ approvals: [], revision: 3 }),
    })
  })

  it("a 100 KB Write review is listed as loading, offers no answer, and is approved once it has loaded whole", async () => {
    const { gateway, source, updates, follow } = started()
    const whole = JSON.stringify({
      file_path: "/tmp/big.txt",
      content: "x".repeat(100_000),
    })
    const asked = permission({ toolName: "Write", argumentsJson: whole })
    let release = () => {}
    const loading = new Promise<void>((resolve) => (release = resolve))
    gateway.once("permissionReview", (normal) => loading.then(normal))
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    follow()
    const shown = await source.transcript(conversationA)
    expect(shown.approvals[0]).toMatchObject({ command: "Write", loading: "reading" })
    // Nothing is answered before the person could see all of what it allows.
    await expect(
      source.approve(
        conversationA,
        approvalId(reviewEntry(asked)),
        "once",
        "person",
        "opt-a",
      ),
    ).rejects.toMatchObject({ reason: "not-supported" })
    expect(gateway.count("answer")).toBe(0)
    release()
    await flush()
    const loaded = transcriptsOf(updates, conversationA).at(-1)
    expect(loaded?.approvals[0]?.command).toBe(`Write ${whole}`)
    expect(loaded?.approvals[0]?.loading).toBeUndefined()
    expect(gateway.count("permissionReview")).toBe(1)
    await source.approve(
      conversationA,
      approvalId(reviewEntry(asked)),
      "once",
      "person",
      "opt-a",
    )
    expect(gateway.calls.find((call) => call.method === "answer")?.args).toEqual([
      {
        review: reviewEntry(asked).review,
        conversationId: conversationA,
        executionId: "turn",
        permissionId: "p1",
      },
      "opt-a",
    ])
  })

  it("a review that could not be read says so, and is read again at once when asked", async () => {
    const { gateway, source, updates, follow } = started()
    const asked = permission()
    gateway.once("permissionReview", async () => {
      throw new NessaRpcError("unavailable", "The gateway could not be reached")
    })
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    follow()
    await source.transcript(conversationA)
    await flush()
    expect(transcriptsOf(updates, conversationA).at(-1)?.approvals[0]).toMatchObject({
      loading: "failed",
    })
    await expect(
      source.approve(
        conversationA,
        approvalId(reviewEntry(asked)),
        "once",
        "person",
        "opt-a",
      ),
    ).rejects.toMatchObject({ reason: "not-supported" })
    source.retryReview?.(conversationA, approvalId(reviewEntry(asked)))
    await flush()
    expect(gateway.count("permissionReview")).toBe(2)
    const loaded = transcriptsOf(updates, conversationA).at(-1)
    expect(loaded?.approvals[0]?.loading).toBeUndefined()
    await source.approve(
      conversationA,
      approvalId(reviewEntry(asked)),
      "once",
      "person",
      "opt-a",
    )
    expect(gateway.count("answer")).toBe(1)
    source.dispose()
  })

  it("W3: approving one of two allow options answers that option", async () => {
    const { gateway, source } = started()
    const asked = permission({
      options: [
        { id: "first", label: "Ship", effect: "allow", remembers: false },
        { id: "second", label: "Run", effect: "allow", remembers: false },
      ],
    })
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await source.transcript(conversationA)
    await source.approve(
      conversationA,
      approvalId(reviewEntry(asked)),
      "once",
      "person",
      "second",
    )
    expect(gateway.calls.find((call) => call.method === "answer")?.args[1]).toBe("second")
  })

  it("W3: approving always with an option that remembers nothing is not supported, and nothing is answered", async () => {
    const { gateway, source } = started()
    const asked = permission()
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await source.transcript(conversationA)
    await expect(
      source.approve(
        conversationA,
        approvalId(reviewEntry(asked)),
        "always",
        "person",
        "opt-a",
      ),
    ).rejects.toMatchObject({ reason: "not-supported" })
    expect(gateway.count("answer")).toBe(0)
  })

  it("W3: approving always with the agent's own don't-ask-again sends that option", async () => {
    const { gateway, source } = started()
    const asked = permission({
      options: [
        { id: "opt-a", label: "Allow", effect: "allow", remembers: false },
        {
          id: "allow_always",
          label: "Don't ask again",
          effect: "allow",
          remembers: true,
        },
      ],
    })
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await source.transcript(conversationA)
    await source.approve(
      conversationA,
      approvalId(reviewEntry(asked)),
      "always",
      "person",
      "allow_always",
    )
    expect(gateway.calls.find((call) => call.method === "answer")?.args[1]).toBe(
      "allow_always",
    )
  })

  it("W3: approving the project allow sends that option", async () => {
    const { gateway, source } = started()
    const asked = permission({
      options: [
        { id: "opt-a", label: "Allow", effect: "allow", remembers: false },
        {
          id: "nessa.remember.allow",
          label: "Always allow in this project",
          effect: "allow",
          remembers: true,
        },
      ],
    })
    gateway.views.set(
      "a",
      view("a", { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await source.transcript("a")
    await source.approve(
      "a",
      approvalId(reviewEntry(asked)),
      "always",
      "person",
      "nessa.remember.allow",
    )
    expect(gateway.calls.find((call) => call.method === "answer")?.args[1]).toBe(
      "nessa.remember.allow",
    )
  })

  it("W4: denying answers the option the gateway says denies; none offered is not supported", async () => {
    const { gateway, source } = started()
    const asked = permission()
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await source.transcript(conversationA)
    await flush()
    await source.deny(conversationA, approvalId(reviewEntry(asked)), "person", "opt-b")
    expect(gateway.calls.find((call) => call.method === "answer")?.args[1]).toBe("opt-b")
    const allowOnly = permission({
      permissionId: "p2",
      options: [{ id: "only", label: "Allow", effect: "allow", remembers: false }],
    })
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "2",
        messages: [running()],
        permissions: [allowOnly],
      }),
    )
    gateway.publish(conversationA)
    await flush()
    await expect(
      source.deny(conversationA, approvalId(reviewEntry(allowOnly)), "person", "only"),
    ).rejects.toMatchObject({
      reason: "not-supported",
    })
    expect(gateway.count("answer")).toBe(1)
  })

  it("W5: an approval no longer asked, or an id this source never wrote, is not waiting", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationA, view(conversationA, { messages: [running()] }))
    await expect(
      source.approve(
        conversationA,
        approvalId(reviewEntry(permission())),
        "once",
        "person",
        "opt-a",
      ),
    ).rejects.toMatchObject({ reason: "not-waiting" })
    await expect(
      source.deny(conversationA, "not-an-id", "person", "opt-b"),
    ).rejects.toMatchObject({
      reason: "not-waiting",
    })
    expect(gateway.count("answer")).toBe(0)
  })

  it("an approval of a review this window never read is refused, and nothing reads it then", async () => {
    const { gateway, source } = started()
    const asked = permission()
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await expect(
      source.approve(
        conversationA,
        approvalId(reviewEntry(asked)),
        "once",
        "person",
        "opt-a",
      ),
    ).rejects.toMatchObject({ reason: "not-waiting" })
    expect(gateway.count("permissionReview")).toBe(0)
    expect(gateway.count("answer")).toBe(0)
  })

  it("a question asked again under the same ids is answered only by its own key, once read", async () => {
    const { gateway, source } = started()
    const first = {
      executionId: "turn",
      questionId: "q1",
      message: "Where should this land?",
      questions: [
        {
          key: "where",
          prompt: "Pick a place",
          multiSelect: false,
          freeText: false,
          required: true,
          options: [{ value: "here", label: "Here" }],
        },
      ],
    }
    gateway.views.set("a", view("a", { messages: [running()], questions: [first] }))
    await source.transcript("a")
    await flush()
    // After a restart the agent asks again under the same ids: another question.
    const again = { ...first, question: "d".repeat(32), message: "Where now?" }
    let release = () => {}
    const reading = new Promise<void>((resolve) => (release = resolve))
    gateway.once("questionReview", (normal) => reading.then(normal))
    gateway.views.set("a", view("a", { messages: [running()], questions: [again] }))
    gateway.publish("a")
    await flush()
    const choices = [{ key: "where", values: ["here"] }]
    // The card the person saw names the first: stale, and nothing is answered.
    await expect(
      source.answerQuestion("a", "turn", "q1", choices, "person", questionKey(first)),
    ).rejects.toMatchObject({ reason: "not-waiting" })
    // The second, not read yet, offers no answer either.
    await expect(
      source.answerQuestion("a", "turn", "q1", choices, "person", again.question),
    ).rejects.toMatchObject({ reason: "not-waiting" })
    expect(gateway.count("answerQuestion")).toBe(0)
    release()
    await flush()
    await source.answerQuestion("a", "turn", "q1", choices, "person", again.question)
    expect(
      gateway.calls.find((call) => call.method === "answerQuestion")?.args[0],
    ).toMatchObject({ question: again.question, message: "Where now?" })
  })

  it("D21: an approval in a conversation let go past the limit follows it again before answering", async () => {
    const { gateway, source } = started()
    const asked = permission()
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    await source.transcript(conversationA)
    for (let i = 0; i < 8; i++) {
      gateway.views.set(`o${i}`, view(`o${i}`))
      await source.transcript(`o${i}`)
    }
    expect(gateway.live(conversationA)).toBe(0)
    await source.approve(
      conversationA,
      approvalId(reviewEntry(asked)),
      "once",
      "person",
      "opt-a",
    )
    expect(subscribesOf(gateway, conversationA)).toHaveLength(2)
    expect(gateway.count("answer")).toBe(1)
  })

  it("W6: archiving says the removal, at the summary's next revision, before it resolves, and lets its subscription go", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    await source.index()
    await source.transcript(conversationA)
    follow()
    updates.length = 0
    await source.archive(conversationA, "person")
    expect(updates).toEqual([
      { kind: "session-removed", sessionId: conversationA, revision: 2 },
    ])
    expect((await source.index()).sessions).toEqual([])
    await flush()
    expect(gateway.live(conversationA)).toBe(0)
  })

  it("W6: a list frame that arrives while an archive is on its way cannot list the session again after it", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.rows.set(conversationB, row(conversationB))
    follow()
    await source.index()
    updates.length = 0
    const archived = deferred<void>()
    gateway.once("archive", (normal) => archived.promise.then(normal))
    const archiving = source.archive(conversationA, "person")
    await flush()
    // Read before the archive took effect: it still names conversationA.
    gateway.rows.set(conversationB, row(conversationB, { preview: "moved" }))
    gateway.publishList()
    await flush()
    archived.resolve()
    await archiving
    await flush()
    expect(updates).toEqual([
      {
        kind: "session",
        session: expect.objectContaining({ id: conversationB, preview: "moved" }),
      },
      { kind: "session-removed", sessionId: conversationA, revision: 2 },
    ])
    expect((await source.index()).sessions.map((session) => session.id)).toEqual([
      conversationB,
    ])
  })

  it("a rename is the gateway's: the summary says the new title, at its next revision, before it resolves", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    updates.length = 0
    await source.rename(conversationA, "Rain plan", "person")
    expect(gateway.calls).toContainEqual({
      method: "rename",
      args: [conversationA, "Rain plan"],
    })
    expect(updates).toEqual([
      {
        kind: "session",
        session: expect.objectContaining({
          id: conversationA,
          title: "Rain plan",
          revision: 2,
        }),
      },
    ])
    // The list frame that follows says the same, and nothing more.
    gateway.publishList()
    await flush()
    expect(updates).toHaveLength(1)
  })

  it("a fork is the gateway's: the new session is listed as the one it was made from before it resolves, and opens on the copied turns", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA, { title: "Trip" }))
    gateway.views.set(
      conversationA,
      view(conversationA, {
        messages: [
          {
            turn: 0,
            executionId: "e1",
            userText: "Plan a trip",
            attachments: [],
            files: [],
            status: "completed" as const,
            parts: [
              {
                offset: 0,
                kind: "text" as const,
                text: "Lisbon",
                toolId: "",
                noticeId: "",
              },
            ],
          },
        ],
      }),
    )
    follow()
    await source.index()
    updates.length = 0
    const forked = await source.fork(conversationA, "person")
    expect(forked).not.toBe(conversationA)
    expect(gateway.calls).toContainEqual({
      method: "fork",
      args: [conversationA, { conversationId: forked }],
    })
    expect(updates).toEqual([
      {
        kind: "session",
        session: expect.objectContaining({ id: forked, title: "Trip", revision: 1 }),
      },
    ])
    const transcript = await source.transcript(forked)
    expect(
      transcript.messages.map((message) => [message.role, messageText(message)]),
    ).toEqual([
      ["user", "Plan a trip"],
      ["agent", "Lisbon"],
      ["handoff", ""],
    ])
    // The list frame that follows says it again, and the source is not taken out.
    gateway.publishList()
    await flush()
    expect((await source.index()).sessions.map((session) => session.id)).toContain(
      conversationA,
    )
  })

  it("a list frame read before a rename was stored does not say the old title after it", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    updates.length = 0
    const renamed = deferred<void>()
    gateway.once("rename", (normal) => renamed.promise.then(normal))
    const renaming = source.rename(conversationA, "Rain plan", "person")
    await flush()
    // Read before the rename is stored: it still carries the old title.
    gateway.publishList()
    await flush()
    renamed.resolve()
    await renaming
    await flush()
    const titles = updates.flatMap((update) =>
      update.kind === "session" && update.session.id === conversationA
        ? [update.session.title]
        : [],
    )
    expect(titles.at(-1)).toBe("Rain plan")
    expect(titles.slice(titles.indexOf("Rain plan"))).toEqual(["Rain plan"])
  })

  it("a list frame that crosses a rename and says another client's later title keeps it", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    updates.length = 0
    // Stored at once, answered later: the frames in between may come after it.
    const answered = deferred<void>()
    gateway.once("rename", (normal) => {
      const result = normal()
      return answered.promise.then(() => result)
    })
    const renaming = source.rename(conversationA, "Rain plan", "person")
    await flush()
    // Another client renames it after this rename was stored; that frame is
    // the only one its rename sends.
    const stored = gateway.rows.get(conversationA)
    if (stored) gateway.rows.set(conversationA, { ...stored, title: "Snow plan" })
    gateway.publishList()
    await flush()
    answered.resolve()
    await renaming
    await flush()
    expect(
      (await source.index()).sessions.find((session) => session.id === conversationA)
        ?.title,
    ).toBe("Snow plan")
  })

  it("a rename back to the title it had, asked while the first is on its way, is asked too", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    const before = (await source.index()).sessions.find(
      (session) => session.id === conversationA,
    )?.title
    updates.length = 0
    const renamed = deferred<void>()
    gateway.once("rename", (normal) => renamed.promise.then(normal))
    const first = source.rename(conversationA, "Rain plan", "person")
    await flush()
    const back = source.rename(conversationA, before ?? "", "person")
    await flush()
    renamed.resolve()
    await Promise.all([first, back])
    await flush()
    expect(gateway.count("rename")).toBe(2)
    const titles = updates.flatMap((update) =>
      update.kind === "session" && update.session.id === conversationA
        ? [update.session.title]
        : [],
    )
    expect(titles.at(-1)).toBe(before)
  })

  it("a rename of a session taken out is refused as unknown and asks nobody", async () => {
    const { gateway, source, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    await source.archive(conversationA, "person")
    await expect(
      source.rename(conversationA, "Rain plan", "person"),
    ).rejects.toMatchObject({
      reason: "unknown-session",
    })
    expect(gateway.count("rename")).toBe(0)
  })

  it("a delete says the removal before it resolves, as an archive does, and a list frame on its way cannot list it again", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.rows.set(conversationB, row(conversationB))
    follow()
    await source.index()
    updates.length = 0
    const deleted = deferred<void>()
    gateway.once("delete", (normal) => deleted.promise.then(normal))
    const deleting = source.delete(conversationA, "person")
    await flush()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.publishList()
    await flush()
    deleted.resolve()
    await deleting
    await flush()
    expect(updates).toContainEqual({
      kind: "session-removed",
      sessionId: conversationA,
      revision: 2,
    })
    expect((await source.index()).sessions.map((session) => session.id)).toEqual([
      conversationB,
    ])
  })

  it("W7: marking read asks nothing of the gateway; pinning is not supported", async () => {
    const { gateway, source } = started()
    await source.markRead(conversationA)
    await expect(source.setPinned(conversationA, true, "person")).rejects.toMatchObject({
      reason: "not-supported",
    })
    expect(gateway.calls).toEqual([])
  })

  it("C5: an archive that never answers settles, and the list frames behind it still apply", async () => {
    const { gateway, source, updates, follow, advance } = started()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    gateway.once("archive", () => new Promise(() => {}))
    const archived = source
      .archive(conversationA, "person")
      .catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await archived).toMatchObject({ reason: "unavailable" })
    gateway.rows.set(conversationA, row(conversationA, { preview: "after" }))
    gateway.publishList()
    await flush()
    expect(updates).toContainEqual({
      kind: "session",
      session: expect.objectContaining({ id: conversationA, preview: "after" }),
    })
  })

  it("W6b: a second archive of a session is refused as unknown, asks nobody, and says no second removal", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA))
    await source.index()
    follow()
    const outcomes = await Promise.allSettled([
      source.archive(conversationA, "person"),
      source.archive(conversationA, "agent"),
    ])
    expect(outcomes[0].status).toBe("fulfilled")
    expect(outcomes[1]).toMatchObject({
      status: "rejected",
      reason: { reason: "unknown-session" },
    })
    expect(gateway.count("archive")).toBe(1)
    expect(kinds(updates)).toEqual(["session-removed"])
  })

  it.each([false, true])(
    "lets the gateway check the entry against a newer selection, running %s",
    async (busy) => {
      const { gateway, source } = started()
      gateway.agentsCatalog = fixtureListing
      await source.index()
      gateway.views.set(
        conversationS,
        view(conversationS, {
          model: model.modelId,
          runtime: runtime(model.modelId, "claude"),
          messages: busy ? [running()] : [],
        }),
      )
      await source.transcript(conversationS)
      gateway.once("send", () => Promise.reject(rpcCode("selection_changed", "no")))
      await expect(
        source.send({
          sessionId: conversationS,
          messageId: "m",
          text: "Again",
          model: { provider: "openai", modelId: "gpt-5" },
          selection: { agent: "codex", modelId: "gpt-5" },
          initiator: "person",
        }),
      ).rejects.toMatchObject({
        reason: "not-supported",
        diagnostic: { code: "selection_changed" },
      })
      const [call] = gateway.calls.filter((call) => call.method === "send")
      expect(call.args[4]).toMatchObject({
        expectedSelection: { agent: "codex", model: "gpt-5" },
        ...(busy ? { mode: "steering" } : {}),
      })
      expect(gateway.count("send")).toBe(1)
    },
  )

  it.each(["send", "steer", "setModel"] as const)(
    "[MODEL-080|test|retry-selection-changed-retargets] refreshes before immediate Retry after %s",
    async (method) => {
      for (const restored of [false, true]) {
        const { gateway, source } = started()
        gateway.agentsCatalog = fixtureListing
        const sessionId = conversationA
        gateway.rows.set(sessionId, row(sessionId))
        gateway.views.set(
          sessionId,
          view(sessionId, {
            model: model.modelId,
            runtime: runtime(model.modelId, "claude"),
            messages: method === "steer" ? [running()] : [],
          }),
        )
        const store = testStore(source)
        store.dispatch(followWorkspace())
        await store.dispatch(loadWorkspace())
        await source.transcript(sessionId)
        await flush()
        const target =
          method === "setModel" ? { ...model, modelId: "claude-sonnet-5" } : model
        const error = rpcCode("selection_changed", "no")
        if (method === "setModel") {
          store.dispatch(changeModel({ sessionId, model: target }))
          gateway.once("setModel", async () => {
            throw error
          })
        } else {
          gateway.once("send", async () => {
            throw error
          })
        }
        const message = { sessionId, initiator: "person" as const, messageId: "m" }
        expect(
          await store.dispatch(sendMessage({ ...message, text: "Keep this selection" })),
        ).toBe("refused")
        const submissions = () => gateway.calls.filter((call) => call.method === "send")
        if (method === "steer")
          expect(submissions()[0].args[4]).toMatchObject({ mode: "steering" })
        const before = submissions().length
        const fresh = deferred()
        gateway.once("subscribe", async (normal) => {
          await fresh.promise
          return normal()
        })
        const retried = store.dispatch(resendMessage(message))
        await flush()
        expect(submissions()).toHaveLength(before)
        expect(gateway.count("switchAgent")).toBe(0)
        expect(gateway.count("setModel")).toBe(method === "setModel" ? 1 : 0)
        const actual = restored ? target.modelId : "gpt-6-astra"
        gateway.views.set(
          sessionId,
          view(sessionId, {
            model: actual,
            runtime: runtime(actual, restored ? "claude" : "codex"),
          }),
        )
        fresh.resolve()
        expect(await retried).toBe("sent")
        expect(subscribesOf(gateway, sessionId).at(-1)).toEqual({})
        expect(gateway.count("read")).toBe(0)
        expect(gateway.count("setModel")).toBe(method === "setModel" ? 1 : 0)
        expect(gateway.count("switchAgent")).toBe(restored ? 0 : 1)
        expect(submissions()).toHaveLength(before + 1)
        for (const { args } of submissions()) {
          expect(args[1]).toBe("Keep this selection")
          expect(args[4]).toMatchObject({
            executionId: message.messageId,
            expectedSelection: { agent: "claude", model: target.modelId },
          })
        }
        source.dispose()
      }
    },
  )

  it("W8: a first message and a resend on another model, before any frame, record nothing the gateway did not say", async () => {
    const { gateway, source } = started()
    const start = { channelId: "gateway-conversations", title: "Hi" }
    // The first message's subscription is still on its way when the resend goes.
    const held = deferred<void>()
    gateway.once("subscribe", (normal) => held.promise.then(normal))
    await source.send({
      sessionId: conversationS,
      messageId: "m1",
      text: "Hi",
      model,
      initiator: "person",
      start,
    })
    const other = { provider: "openai", modelId: "gpt-5" }
    // Not said yet: it cannot be told, so it goes — and it runs on what the gateway created.
    await source.send({
      sessionId: conversationS,
      messageId: "m2",
      text: "Hi",
      model: other,
      initiator: "person",
      start,
    })
    // Each first message opens (`create` reopens, keeping the model it was created with).
    expect(gateway.count("create")).toBe(2)
    expect(gateway.count("send")).toBe(2)
    held.resolve()
  })

  it("W8: an unknown model cannot be compared, so the message goes", async () => {
    const { gateway, source } = started()
    gateway.views.set(conversationA, view(conversationA))
    await source.transcript(conversationA)
    await source.send({
      sessionId: conversationA,
      messageId: "m",
      text: "Hi",
      model: { provider: "openai", modelId: "gpt-5" },
      initiator: "person",
    })
    expect(gateway.count("send")).toBe(1)
  })

  it("a frame during creation cannot replace the expected selection", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = fixtureListing
    await source.index()
    const [runs, agent] = lastListed()
    const other = catalogModels(fixtureCatalog).find(
      (each) => each.modelId !== runs.modelId || each.provider !== runs.provider,
    )!
    gateway.views.set(
      conversationS,
      view(conversationS, { model: runs.modelId, runtime: runtime(runs.modelId, agent) }),
    )
    // While the first message's create is on its way, a frame says what the conversation runs.
    gateway.once("create", async (normal) => {
      await source.transcript(conversationS)
      return normal()
    })
    await expect(
      source.send({
        sessionId: conversationS,
        messageId: "m",
        text: "Hi",
        model: { provider: other.provider, modelId: other.modelId },
        initiator: "person",
        start: { channelId: "gateway-conversations", title: "Hi" },
      }),
    ).resolves.toBeUndefined()
    expect(gateway.calls.find((call) => call.method === "send")?.args[4]).toMatchObject({
      expectedSelection: { model: other.modelId },
    })
  })

  it("does not send or create a chat when the model has no catalogue agent", async () => {
    const { gateway, source } = started()
    await expect(
      source.send({
        sessionId: conversationA,
        messageId: "m",
        text: "hello",
        model: { provider: "missing-provider", modelId: model.modelId },
        initiator: "person",
        start: { channelId: "gateway-conversations", title: "Hi" },
      }),
    ).rejects.toMatchObject({ reason: "not-supported" })
    expect(
      gateway.calls.filter((call) => call.method === "send" || call.method === "create"),
    ).toEqual([])
  })

  it("F5: a message the client refuses before sending is not supported, not a fault", async () => {
    const { gateway, source } = started()
    await expect(
      source.send({
        sessionId: conversationA,
        messageId: "m",
        text: "x".repeat(9000),
        model,
        initiator: "person",
      }),
    ).rejects.toMatchObject({ reason: "not-supported" })
    expect(gateway.count("send")).toBe(0)
  })

  it("C6: an approval whose call settled unavailable is never sent, so the person's later answer is the one taken", async () => {
    const { gateway, source, advance } = started()
    const asked = permission()
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "1", messages: [running()], permissions: [asked] }),
    )
    // Shown, then let go past the limit, so the approval follows it again.
    await source.transcript(conversationA)
    await flush()
    for (let i = 0; i < 8; i++) {
      gateway.views.set(`o${i}`, view(`o${i}`))
      await source.transcript(`o${i}`)
    }
    // The conversation's subscription answers only after the approval's call has settled.
    const held = deferred<void>()
    gateway.once("subscribe", (normal) => held.promise.then(normal))
    const approving = source
      .approve(conversationA, approvalId(reviewEntry(asked)), "once", "person", "opt-a")
      .catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await approving).toMatchObject({ reason: "unavailable" })
    held.resolve()
    await flush()
    expect(gateway.count("answer")).toBe(0)
    // The person answers again, and that is the answer taken.
    await source.deny(conversationA, approvalId(reviewEntry(asked)), "person", "opt-b")
    expect(
      gateway.calls
        .filter((call) => call.method === "answer")
        .map((call) => call.args[1]),
    ).toEqual(["opt-b"])
  })

  it("C6: a delete whose call settled unavailable is let go, so a reconnect never sends it again", async () => {
    const { gateway, source, advance } = started()
    gateway.rows.set(conversationA, row(conversationA))
    await source.index()
    gateway.once("delete", () => new Promise(() => {}))
    const deleting = source
      .delete(conversationA, "person")
      .catch((error: unknown) => error)
    await flush()
    const signal = () =>
      (gateway.calls.find((call) => call.method === "delete")?.args[1] as CallOptions)
        .signal
    expect(signal()?.aborted).toBe(false)
    await advance(timing.callMs)
    expect(await deleting).toMatchObject({ reason: "unavailable" })
    expect(signal()?.aborted).toBe(true)
  })

  it("C6: a message and a note whose call settled unavailable are let go, so a reconnect never sends them again", async () => {
    const { gateway, source, advance } = started()
    gateway.views.set(conversationA, view(conversationA))
    gateway.rows.set(conversationA, row(conversationA))
    await source.index()
    await source.transcript(conversationA)
    gateway.views.set("shared", view("shared"))
    source.guests([{ conversationId: "shared", access: "comment" }])
    await flush()
    gateway.once("send", () => new Promise(() => {}))
    gateway.once("message", () => new Promise(() => {}))
    const saying = [
      source.send({
        sessionId: conversationA,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
      }),
      source.comment("shared", "Later"),
    ].map((asked) => asked.catch((error: unknown) => error))
    await flush()
    const letGo = () => gateway.chatSignals.map((signal) => signal?.aborted)
    expect(letGo()).toEqual([false, false])
    await advance(timing.callMs)
    for (const said of saying) expect(await said).toMatchObject({ reason: "unavailable" })
    expect(letGo()).toEqual([true, true])
  })

  it("C6: a first message whose call settled before the gateway answered sends neither create nor message", async () => {
    const gateway = fakeGateway()
    const arriving = deferred<FakeGateway["client"]>()
    const { source, advance } = started(gateway, () => arriving.promise)
    void source.index().catch(() => undefined)
    const sending = source
      .send({
        sessionId: conversationS,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
        start: { channelId: "gateway-conversations", title: "Hi" },
      })
      .catch((error: unknown) => error)
    await advance(timing.callMs - 1)
    expect(await Promise.race([sending, Promise.resolve("pending")])).toBe("pending")
    // Connected just in time for the connection, too late for this message's call.
    const ready = gateway.client
    await advance(1)
    arriving.resolve(ready)
    await flush()
    expect(await sending).toMatchObject({ reason: "unavailable" })
    expect(gateway.count("create")).toBe(0)
    expect(gateway.count("send")).toBe(0)
  })

  it("C6: a message into a conversation on a workspace waits the workspace budget, and says so to the client", async () => {
    const { gateway, source, advance } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(
      conversationA,
      view(conversationA, {
        lease: {
          state: "ended",
          revision: 2,
          environment: "boat",
          sandbox: "harness_default",
          cause: "closed",
          cleanup: "confirmed",
          droppedEvents: 0,
        },
      }),
    )
    await source.index()
    await source.transcript(conversationA)
    const waking = deferred<unknown>()
    gateway.once("send", () => waking.promise)
    const sending = source
      .send({
        sessionId: conversationA,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
      })
      .catch((error: unknown) => error)
    // Past the ordinary budget, the workspace is still being woken: still on its way.
    await advance(timing.callMs)
    expect(await Promise.race([sending, Promise.resolve("pending")])).toBe("pending")
    expect(gateway.calls.find((call) => call.method === "send")?.args.at(-1)).toEqual({
      waitsOnWorkspace: true,
    })
    waking.resolve({
      conversationId: conversationA,
      executionId: "m",
      disposition: "queued",
      requestId: "r",
    })
    await flush()
    expect(await sending).not.toBeInstanceOf(Error)
  })

  it("C6: a first message in a channel waits the workspace budget while its workspace is made", async () => {
    const { gateway, source, advance } = started()
    const made = deferred<unknown>()
    gateway.once("create", () => made.promise)
    const sending = source
      .send({
        sessionId: conversationS,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
        start: { channelId: "ch_aaaaaaaaaa", title: "Hi" },
      })
      .catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await Promise.race([sending, Promise.resolve("pending")])).toBe("pending")
    made.resolve({ conversationId: conversationS })
    await flush()
    expect(await sending).not.toBeInstanceOf(Error)
    expect(gateway.calls.find((call) => call.method === "send")?.args.at(-1)).toEqual({
      waitsOnWorkspace: true,
    })
  })

  it("C6: a message into a conversation that runs here keeps the ordinary budget", async () => {
    const { gateway, source, advance } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(
      conversationA,
      view(conversationA, {
        lease: {
          state: "ended",
          revision: 2,
          environment: "here",
          sandbox: "harness_default",
          cause: "closed",
          cleanup: "confirmed",
          droppedEvents: 0,
        },
      }),
    )
    await source.index()
    await source.transcript(conversationA)
    gateway.once("send", () => new Promise(() => {}))
    const sending = source
      .send({
        sessionId: conversationA,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
      })
      .catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await sending).toMatchObject({ reason: "unavailable" })
    expect(gateway.calls.find((call) => call.method === "send")?.args).toHaveLength(5)
  })

  it("C6: a first message in a channel gets the whole workspace budget for its send after a slow create", async () => {
    const { gateway, source, advance } = started()
    const made = deferred<unknown>()
    gateway.once("create", () => made.promise)
    const taken = deferred<unknown>()
    gateway.once("send", () => taken.promise)
    const sending = source
      .send({
        sessionId: conversationS,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
        start: { channelId: "ch_aaaaaaaaaa", title: "Hi" },
      })
      .catch((error: unknown) => error)
    await advance(timing.workspaceCallMs - 1)
    made.resolve({ conversationId: conversationS })
    await flush()
    await advance(timing.workspaceCallMs - 1)
    expect(await Promise.race([sending, Promise.resolve("pending")])).toBe("pending")
    // A send the gateway never answers still settles, on its own budget.
    await advance(1)
    expect(await sending).toMatchObject({ reason: "unavailable" })
  })

  it("C6: a message whose create answered after its call settled is not sent", async () => {
    const { gateway, source, advance } = started()
    const created = deferred<unknown>()
    gateway.once("create", () => created.promise)
    const sending = source
      .send({
        sessionId: conversationS,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
        start: { channelId: "gateway-conversations", title: "Hi" },
      })
      .catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await sending).toMatchObject({ reason: "unavailable" })
    created.resolve({ conversationId: conversationS })
    await flush()
    expect(gateway.count("send")).toBe(0)
  })

  it("R8: a session taken out is not followed, not sent to, and not opened by the subscriptions", async () => {
    const { gateway, source, follow, advance } = started()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA, { messages: [running()] }))
    await source.index()
    await source.archive(conversationA, "person")
    await expect(source.transcript(conversationA)).rejects.toMatchObject({
      reason: "unknown-session",
    })
    await expect(
      source.send({
        sessionId: conversationA,
        messageId: "m",
        text: "Hi",
        model,
        initiator: "person",
      }),
    ).rejects.toMatchObject({ reason: "unknown-session" })
    follow()
    await advance(timing.retryMs * 3)
    expect(gateway.count("subscribe")).toBe(0)
    expect(gateway.count("send")).toBe(0)
  })

  it("R8, W6b: a session archived before any list named it is remembered as taken out", async () => {
    const { gateway, source } = started()
    const start = { channelId: "gateway-conversations", title: "Hi" }
    await source.send({
      sessionId: conversationS,
      messageId: "m1",
      text: "Hi",
      model,
      initiator: "person",
      start,
    })
    await source.archive(conversationS, "person")
    await expect(source.archive(conversationS, "person")).rejects.toMatchObject({
      reason: "unknown-session",
    })
    await expect(
      source.send({
        sessionId: conversationS,
        messageId: "m2",
        text: "Hi",
        model,
        initiator: "person",
        start,
      }),
    ).rejects.toMatchObject({ reason: "unknown-session" })
    expect(gateway.count("archive")).toBe(1)
    expect(gateway.count("create")).toBe(1)
  })

  it("S3b: a session listed again after its removal is not said to wait on the person from its old frame", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.rows.set(conversationA, row(conversationA, { running: true }))
    gateway.views.set(
      conversationA,
      view(conversationA, { messages: [running()], permissions: [permission()] }),
    )
    follow()
    await source.index()
    await source.transcript(conversationA)
    gateway.rows.delete(conversationA)
    gateway.publishList()
    await flush()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.publishList()
    await flush()
    const relisted = updates.filter((update) => update.kind === "session").pop()
    expect(relisted).toMatchObject({ session: { id: conversationA, status: "idle" } })
  })
})

it.each([false, true])(
  "[MODEL-080|test|selection-waiters] expires one selection read with another still pending: %s",
  async (overlap) => {
    const { gateway, source, advance, updates, follow } = started()
    gateway.views.set("a", view("a"))
    follow()
    await source.transcript("a")
    const firstFrame = deferred()
    gateway.once("subscribe", async (normal) => {
      await firstFrame.promise
      return normal()
    })
    const first = expect(source.transcript("a", "fresh")).rejects.toMatchObject({
      reason: "unavailable",
    })
    await advance(timing.callMs / 2)
    const other = overlap
      ? expect(source.transcript("a", "fresh")).rejects.toMatchObject({
          reason: "unavailable",
        })
      : undefined
    await advance(timing.callMs / 2)
    await first
    const preference = source.setUsageLimitAutoContinue(true, "person")
    const result = overlap
      ? expect(preference).rejects.toMatchObject({ reason: "unavailable" })
      : expect(preference).resolves.toBeUndefined()
    await flush()
    firstFrame.resolve()
    await Promise.all([other, result])
    expect(
      updates.some(
        (update) =>
          update.kind === "transcript" && update.transcript.usageLimitAutoContinue,
      ),
    ).toBe(!overlap)
    source.dispose()
  },
)

describe("refusals are typed (F)", () => {
  const rpc = (code: string, applied: "no" | "unknown" = "no") => rpcCode(code, applied)
  const refused = (code: string, applied: "no" | "unknown" = "no") =>
    new Refusal("conversation.send", code, applied, {
      message: "message text nobody parses",
      listed: true,
    })

  it.each([
    ["agent_startup_deadline", false],
    [undefined, true],
  ] as const)(
    "[MODEL-080|test|answer-admission-unknown] keeps the client's admission certainty for %s",
    (code, uncertain) => {
      const error = code
        ? refused(code)
        : new CallFailed("conversation.send", "lost", "unknown")
      expect(refusalOf(error)).toMatchObject({ reason: "unavailable", uncertain })
    },
  )

  it("F1: a deleted conversation, or one not found, is an unknown session", () => {
    expect(refusalOf(rpc("conversation_deleted"))).toMatchObject({
      reason: "unknown-session",
    })
    expect(refusalOf(refused("conversation_not_found"))).toMatchObject({
      reason: "unknown-session",
    })
  })

  it("F2: a stale permission is not waiting", () => {
    expect(refusalOf(refused("stale_permission"))).toMatchObject({
      reason: "not-waiting",
    })
  })

  // A bare NessaRpcError comes only from a subscription or an observe page,
  // which the client wraps in nothing: certain, since a read takes no effect.
  it("F3: a subscription refused for good is not supported", () => {
    expect(refusalOf(rpc("agent_not_configured"))).toMatchObject({
      reason: "agent-not-configured",
      diagnostic: { code: "agent_not_configured" },
    })
    for (const code of [
      "agent_unsupported",
      "conversations_not_configured",
      "model_unavailable",
      "invalid_request",
      "submission_conflict",
      "conversation_state_unreadable",
      "conversation_configuration_changed",
    ])
      expect(refusalOf(rpc(code))).toMatchObject({ reason: "not-supported" })
  })

  it("F3: a code for what may yet be done, an unknown one, or no answer is unavailable", () => {
    for (const error of [
      rpc("temporarily_unavailable"),
      rpc("conversation_capacity"),
      rpc("submission_unresolved"),
      rpc("subscription_capacity"),
      rpc("a_code_nobody_taught_this_build"),
      new NessaConnectionClosedError(1006, ""),
      new CallFailed("conversation.answer", "lost", "unknown"),
    ])
      expect(refusalOf(error)).toMatchObject({ reason: "unavailable" })
  })

  it("F3: a fault that is no answer is passed on as it is, for the window to log", async () => {
    const { gateway, source } = started()
    const fault = new Error("Invalid conversation response")
    gateway.once("followList", () => Promise.reject(fault))
    await expect(source.index()).rejects.toBe(fault)
  })

  it.each([
    ["conversation_deleted", "no", "unknown-session", false],
    ["agent_not_configured", "no", "agent-not-configured", false],
    ["agent_not_configured", "unknown", "unavailable", true],
    ["stale_permission", "unknown", "not-waiting", true],
    ["a_code_nobody_taught_this_build", "no", "unavailable", false],
  ] as const)(
    "F4: a plain call refused %s with applied %s is %s",
    (code, applied, reason, uncertain) => {
      const error = new Refusal("conversation.create", code, applied, {
        message: "message text nobody parses",
        listed: true,
      })
      expect(refusalOf(error)).toMatchObject({
        reason,
        uncertain,
        diagnostic: { code },
      })
    },
  )

  it("F4: a plain call refused for a reason the client words is said in those words", () => {
    const refused = new Refusal("conversation.create", "selection_changed", "no", {
      message: "message text nobody parses",
      listed: true,
    })
    expect(refusalOf(refused)).toMatchObject({
      diagnostic: { message: "The model changed in another window." },
    })
    const unworded = new Refusal("conversation.send", "submission_conflict", "no", {
      message: "submission_conflict",
      listed: true,
    })
    expect(refusalOf(unworded)).toMatchObject({
      diagnostic: { message: "Conversation command failed", code: "submission_conflict" },
    })
  })

  it.each([
    ["not_connected", "no", false],
    ["lost", "unknown", true],
    ["timed_out", "unknown", true],
  ] as const)(
    "F4: a plain call that failed %s is unavailable, and may have been done only when sent",
    (why, applied, uncertain) => {
      expect(
        refusalOf(new CallFailed("conversation.rename", why, applied)),
      ).toMatchObject({ reason: "unavailable", uncertain })
    },
  )

  it("F4: a refusal for good the client cannot say was refused before it ran may have been done", () => {
    expect(refusalOf(refused("submission_conflict", "unknown"))).toMatchObject({
      reason: "unavailable",
    })
    expect(refusalOf(refused("agent_not_configured"))).toMatchObject({
      reason: "agent-not-configured",
    })
    // Where the target stands holds whatever the command did.
    expect(refusalOf(refused("stale_permission"))).toMatchObject({
      reason: "not-waiting",
    })
  })

  it("traces a refused subscription with the session, the subject, and the gateway code", async () => {
    const debug = vi.spyOn(console, "debug").mockImplementation(() => {})
    const warn = quiet()
    try {
      const { gateway, source } = started()
      gateway.once("subscribe", () => Promise.reject(rpcCode("temporarily_unavailable")))
      await expect(source.transcript(conversationA)).rejects.toMatchObject({
        reason: "unavailable",
      })
      expect(debug).toHaveBeenCalledWith("[nessa] conversation read asked", {
        subject: "conversation",
        method: "conversation.subscribe",
        sessionId: conversationA,
      })
      expect(warn).toHaveBeenCalledWith("[nessa] conversation read refused", {
        subject: "conversation",
        method: "conversation.subscribe",
        sessionId: conversationA,
        reason: "unavailable",
        code: "temporarily_unavailable",
      })
      expect(JSON.stringify(warn.mock.calls)).not.toContain("message text nobody parses")

      debug.mockClear()
      warn.mockClear()
      gateway.once("subscribe", () =>
        Promise.reject(new NessaConnectionClosedError(1001, "going away")),
      )
      await expect(source.transcript(conversationA)).rejects.toMatchObject({
        reason: "unavailable",
      })
      expect(warn).toHaveBeenCalledWith("[nessa] conversation read refused", {
        subject: "conversation",
        method: "conversation.subscribe",
        sessionId: conversationA,
        reason: "unavailable",
        code: "1001",
        closeReason: "transport_interrupted",
        socket: "closed",
      })
      expect(JSON.stringify(warn.mock.calls)).not.toContain("going away")

      debug.mockClear()
      warn.mockClear()
      gateway.once("followList", () => Promise.reject(rpcCode("temporarily_unavailable")))
      await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
      expect(debug).toHaveBeenCalledWith("[nessa] conversation read asked", {
        subject: "index",
        method: "conversation.followList",
      })
      expect(warn).toHaveBeenCalledWith("[nessa] conversation read refused", {
        subject: "index",
        method: "conversation.followList",
        reason: "unavailable",
        code: "temporarily_unavailable",
      })
    } finally {
      debug.mockRestore()
      warn.mockRestore()
    }
  })
})

describe("through the window's store, unchanged", () => {
  it("opens on the gateway's conversations, shows one, follows it, and resyncs on reconnect", async () => {
    const { gateway, source } = started()
    gateway.rows.set(conversationA, row(conversationA, { running: true }))
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        messages: [
          {
            ...running("turn"),
            parts: [
              {
                offset: 0,
                kind: "text",
                text: "Working on it",
                toolId: "",
                noticeId: "",
              },
            ],
          },
        ],
      }),
    )
    const store = testStore(source)
    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    await flush()
    const state = () => store.getState().workspace
    expect(state().status).toBe("ready")
    expect(Object.keys(state().sessions)).toEqual([conversationA])
    expect(state().transcripts[conversationA]?.messages.map(messageText)).toEqual([
      "Run the tests",
      "Working on it",
    ])
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "2", messages: [running("turn")] }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(state().transcripts[conversationA]?.revision).toBe(2)
    const lists = gateway.count("followList")
    gateway.setState({
      status: "reconnecting",
      attempt: 1,
      error: new NessaConnectionClosedError(1006, ""),
    })
    gateway.setState({ status: "connected" })
    await flush()
    expect(gateway.count("followList")).toBe(lists + 1)
    expect(state().status).toBe("ready")
  })

  it("sends a message the window's conversation then shows under its id", async () => {
    const { gateway, source } = started()
    gateway.agentsCatalog = fixtureListing
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(
      conversationA,
      view(conversationA, {
        model: model.modelId,
        runtime: runtime(model.modelId, "claude"),
      }),
    )
    const store = testStore(source)
    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    await flush()
    gateway.once("send", async (normal) => {
      const { executionId } = gateway.calls[gateway.calls.length - 1].args[4] as {
        executionId: string
      }
      gateway.rows.set(
        conversationA,
        row(conversationA, { running: true, updatedAtMs: 3_000 }),
      )
      gateway.views.set(
        conversationA,
        view(conversationA, {
          revision: "2",
          messages: [{ ...running(executionId), userText: "Hello there" }],
        }),
      )
      const sent = await normal()
      gateway.publish(conversationA)
      return sent
    })
    const outcome = await store.dispatch(
      sendMessage({ sessionId: conversationA, text: "Hello there", initiator: "person" }),
    )
    expect(outcome).toBe("sent")
    await flush()
    // The gateway's conversation holds it under the id it was sent with: the outbox lets it go.
    expect(store.getState().workspace.outbox[conversationA]).toBeUndefined()
    expect(
      store.getState().workspace.transcripts[conversationA]?.messages.map(messageText),
    ).toEqual(["Hello there"])
  })
})

describe("MCP Apps (#384)", () => {
  /** A source whose apps are a recorder, told each view and each deletion. */
  function withApps(gateway: FakeGateway = fakeGateway()) {
    const { clock, advance } = manualClock()
    const told: (["observe", string, string] | ["forget", string])[] = []
    const source = gatewaySource({
      connect: () => Promise.resolve(gateway.client),
      clock,
      timing,
      apps: {
        observe: (seen) => told.push(["observe", seen.conversationId, seen.revision]),
        forget: (conversationId) => told.push(["forget", conversationId]),
      },
    })
    const updates: WorkspaceUpdate[] = []
    const follow = () => source.subscribe((update) => updates.push(update))
    return { gateway, source, told, updates, follow, advance }
  }

  const appTool = {
    executionId: "turn",
    toolId: "call-1",
    title: "show_chart",
    kind: "other" as const,
    status: "running" as const,
    details: "",
    input: "",
    nativeHooks: "off" as const,
    catalog: { revision: 1, source: "baseline", overrideState: "none" },
    snapshotId: 1,
    gatewayEpoch: "0123456789abcdef0123456789abcdef",
    mcp: { server: "mcptest", tool: "show_chart", resourceUri: "ui://t/chart.html" },
  }

  it("each view applied is told to the apps in the order applied, and the same view is not told twice", async () => {
    const { gateway, source, told } = withApps()
    gateway.views.set(conversationA, view(conversationA, { revision: "1", title: "1" }))
    await source.transcript(conversationA)
    gateway.publish(conversationA)
    await flush()
    gateway.views.set(conversationA, view(conversationA, { revision: "2", title: "2" }))
    gateway.publish(conversationA)
    await flush()
    expect(told).toEqual([
      ["observe", conversationA, "1"],
      ["observe", conversationA, "2"],
    ])
  })

  it("a subscription let go is not told: one whose open outlived its call", async () => {
    const { gateway, source, told, advance } = withApps()
    gateway.views.set(conversationA, view(conversationA, { revision: "late" }))
    const held = deferred<void>()
    gateway.once("subscribe", (normal) => held.promise.then(normal))
    const call = source.transcript(conversationA).catch((error: unknown) => error)
    await advance(timing.callMs)
    expect(await call).toMatchObject({ reason: "unavailable" })
    held.resolve()
    await flush()
    expect(told).toEqual([])
    expect(gateway.live(conversationA)).toBe(0)
  })

  it("an app's widget is named in its conversation, so two conversations' calls under one id are two widgets", async () => {
    const { gateway, source } = withApps()
    const tools = [appTool]
    const messages = [
      {
        ...running(),
        parts: [
          { offset: 0, kind: "tool" as const, text: "", toolId: "call-1", noticeId: "" },
        ],
      },
    ]
    gateway.views.set(conversationA, view(conversationA, { tools, messages }))
    gateway.views.set(conversationB, view(conversationB, { tools, messages }))
    const widgetOf = async (id: string) =>
      (await source.transcript(id)).messages
        .flatMap((message) => message.parts)
        .find((part) => part.kind === "widget")
    const [a, b] = [await widgetOf(conversationA), await widgetOf(conversationB)]
    expect(a).toBeDefined()
    expect(b).toBeDefined()
    expect(a).not.toEqual(b)
  })

  it.each(["conversation_erasure_incomplete", "audit_unavailable"])(
    "a delete refused with %s happened all the same: the row goes and the apps forget it, and the failure still says so",
    async (code) => {
      const { gateway, source, told, updates, follow } = withApps()
      gateway.rows.set(conversationA, row(conversationA))
      gateway.rows.set(conversationB, row(conversationB))
      follow()
      await source.index()
      updates.length = 0
      gateway.once("delete", () => Promise.reject(rpcCode(code)))
      await expect(source.delete(conversationA, "person")).rejects.toBeDefined()
      await flush()
      expect(kinds(updates)).toContain("session-removed")
      expect(told).toContainEqual(["forget", conversationA])
      expect((await source.index()).sessions.map((session) => session.id)).toEqual([
        conversationB,
      ])
    },
  )

  it("a delete refused otherwise may not have happened: the row stays", async () => {
    const { gateway, source, updates, follow } = withApps()
    gateway.rows.set(conversationA, row(conversationA))
    follow()
    await source.index()
    updates.length = 0
    gateway.once("delete", () => Promise.reject(rpcCode("temporarily_unavailable")))
    await expect(source.delete(conversationA, "person")).rejects.toBeDefined()
    await flush()
    expect(kinds(updates)).not.toContain("session-removed")
    expect((await source.index()).sessions.map((session) => session.id)).toEqual([
      conversationA,
    ])
  })

  it("D4: a conversation the gateway says was deleted is forgotten by the apps, after it is taken out", async () => {
    const { gateway, source, told, updates, follow } = withApps()
    gateway.rows.set(conversationA, row(conversationA))
    gateway.views.set(conversationA, view(conversationA))
    await source.index()
    follow()
    await source.transcript(conversationA)
    gateway.end(conversationA, { reason: "refused", code: "conversation_deleted" })
    await flush()
    expect(kinds(updates)).toContain("session-removed")
    expect(told).toEqual([
      ["observe", conversationA, "r1"],
      ["forget", conversationA],
    ])
  })

  it("[LIBTAB-003|unit|only-its-computer-says-a-chat-is-deleted] tells a deleted chat from one that is only not listed", async () => {
    const { gateway, source } = withApps()
    await expect(source.chatFate?.(conversationA)).resolves.toBe("kept")
    gateway.once("whoami", () => Promise.reject(rpcCode("conversation_deleted")))
    await expect(source.chatFate?.(conversationA)).resolves.toBe("deleted")
    gateway.once("whoami", () => Promise.reject(rpcCode("conversation_not_found")))
    await expect(source.chatFate?.(conversationA)).resolves.toBe("missing")
    gateway.once("whoami", () => Promise.reject(rpcCode("temporarily_unavailable")))
    await expect(source.chatFate?.(conversationA)).rejects.toBeDefined()
  })

  it("a subscription refused as deleted is forgotten too", async () => {
    const { gateway, source, told } = withApps()
    gateway.once("subscribe", () => Promise.reject(rpcCode("conversation_deleted")))
    await expect(source.transcript(conversationA)).rejects.toMatchObject({
      reason: "unknown-session",
    })
    expect(told).toEqual([["forget", conversationA]])
  })

  it("not found, an archive, or a complete list that leaves it out forgets nothing: a closed or archived conversation comes back", async () => {
    const { gateway, source, told, follow } = withApps()
    follow()
    // Not found may be this caller's alone.
    await source.transcript("missing").catch(() => undefined)
    // Archived here.
    gateway.rows.set(conversationB, row(conversationB))
    gateway.publishList()
    await source.index()
    await source.archive(conversationB, "person")
    // Missing from a complete list: archived or deleted elsewhere, which a list cannot tell.
    gateway.rows.set("c", row("c"))
    gateway.publishList()
    await flush()
    gateway.rows.delete("c")
    gateway.publishList()
    await flush()
    expect(told).toEqual([])
  })

  it("the apps' fault is theirs: the frame still applies and is said", async () => {
    const gateway = fakeGateway()
    const { clock } = manualClock()
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const source = gatewaySource({
      connect: () => Promise.resolve(gateway.client),
      clock,
      timing,
      apps: {
        observe: () => {
          throw new Error("app registry broke")
        },
        forget: () => {},
      },
    })
    const updates: WorkspaceUpdate[] = []
    source.subscribe((update) => updates.push(update))
    gateway.views.set(conversationA, view(conversationA))
    await expect(source.transcript(conversationA)).resolves.toMatchObject({
      sessionId: conversationA,
    })
    expect(kinds(updates)).toContain("transcript")
    expect(error).toHaveBeenCalled()
    error.mockRestore()
  })

  it("an app's calls go on the client the source holds, and none once it is disposed", async () => {
    const { gateway, source } = withApps()
    expect(await source.connected()).toBe(gateway.client)
    await source.index()
    expect(await source.connected()).toBe(gateway.client)
    source.dispose()
    await expect(source.connected()).rejects.toMatchObject({ reason: "unavailable" })
  })
})

describe("an app's review is shown after its turn ended (#436)", () => {
  const ended = { ...running(), status: "completed" as const }
  const appReview = permission({
    permissionId: "app-1",
    title: "An app asks to run app_delete_row on mcptest",
    toolName: "app_delete_row",
    origin: { kind: "app", server: "mcptest", tool: "app_delete_row" },
    options: [
      { id: "allow", label: "Allow", effect: "allow", remembers: false },
      { id: "deny", label: "Deny", effect: "deny", remembers: false },
    ],
  })

  /** Conversations whose turns have ended, listed and followed by the window, none opened. */
  async function idle(ids: readonly string[] = [conversationA], setup = started()) {
    for (const id of ids) {
      setup.gateway.rows.set(id, row(id))
      setup.gateway.views.set(id, view(id, { revision: "1", messages: [ended] }))
    }
    setup.follow()
    await setup.source.index()
    return setup
  }

  it("P2, P3, D11: an app's call follows its conversation, and the review it opens is shown as the app's", async () => {
    const { gateway, source, updates } = await idle()
    const answer = deferred<string>()
    const call = source.appCall(conversationA, () => answer.promise)
    await flush()
    expect(gateway.live(conversationA)).toBe(1)
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "2", messages: [ended] }),
    )
    gateway.publish(conversationA)
    await flush()
    // The review is a live fact of the view: the fold's revision stays.
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "2", messages: [ended], permissions: [appReview] }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(updates).toContainEqual({
      kind: "transcript",
      transcript: expect.objectContaining({
        sessionId: conversationA,
        approvals: [
          {
            id: approvalId(reviewEntry(appReview)),
            command: "app_delete_row {}",
            reason: "An app asks to run app_delete_row on mcptest",
            origin: { kind: "app", server: "mcptest", tool: "app_delete_row" },
            options: [
              { id: "allow", label: "Allow", choice: "once" },
              { id: "deny", label: "Deny", choice: "deny" },
            ],
            ask: "tool",
          },
        ],
      }),
    })
    expect(updates).toContainEqual({
      kind: "session",
      session: expect.objectContaining({ id: conversationA, status: "needs-you" }),
    })
    answer.resolve("answered")
    // The call settles as the app's own call did; the conversation stays followed.
    expect(await call).toBe("answered")
    await flush()
    expect(gateway.live(conversationA)).toBe(1)
  })

  it("P4: the person's answer to an app's review goes to the gateway by the option's id", async () => {
    const { gateway, source, updates } = await idle()
    const answer = deferred<string>()
    void source.appCall(conversationA, () => answer.promise)
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "2", messages: [ended], permissions: [appReview] }),
    )
    await flush()
    gateway.onceAnswer(async (normal) => {
      answer.resolve("allowed")
      return normal()
    })
    await source.approve(
      conversationA,
      approvalId(reviewEntry(appReview)),
      "once",
      "person",
      "allow",
    )
    expect(gateway.calls.find((call) => call.method === "answer")?.args).toEqual([
      {
        review: reviewEntry(appReview).review,
        conversationId: conversationA,
        executionId: "turn",
        permissionId: "app-1",
      },
      "allow",
    ])
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "3", messages: [ended] }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(updates).toContainEqual({
      kind: "transcript",
      transcript: expect.objectContaining({ approvals: [], revision: 3 }),
    })
  })

  it("P7: a call that is refused, or throws before it is sent, is passed on as it was", async () => {
    const { source } = await idle()
    const refusal = new Error("mcp_tool_not_for_app")
    await expect(
      source.appCall(conversationA, () => Promise.reject(refusal)),
    ).rejects.toBe(refusal)
    const thrown = new TypeError("past the bounds")
    await expect(
      source.appCall(conversationA, () => {
        throw thrown
      }),
    ).rejects.toBe(thrown)
  })

  it("P8: a call in one conversation follows that conversation alone", async () => {
    const { gateway, source } = await idle([conversationA, conversationB])
    const answer = deferred<string>()
    void source.appCall(conversationA, () => answer.promise)
    await flush()
    expect(gateway.live(conversationA)).toBe(1)
    expect(gateway.live(conversationB)).toBe(0)
    answer.resolve("done")
  })

  it("P9: a conversation taken out is not followed for an app's call, which still goes to the gateway", async () => {
    const { gateway, source } = await idle()
    gateway.rows.delete(conversationA)
    gateway.publishList()
    await flush()
    const asked = vi.fn(() => Promise.resolve("answered"))
    await expect(source.appCall(conversationA, asked)).resolves.toBe("answered")
    await flush()
    expect(asked).toHaveBeenCalledTimes(1)
    expect(gateway.count("subscribe")).toBe(0)
  })
})

// d2dbcd60f2 (#400) retained caller-owned message/model references across create.
it("PS16: captures immutable workspace intent before creation can await", async () => {
  const { gateway, source } = started()
  const created = deferred<void>()
  gateway.once("create", (normal) => created.promise.then(normal))
  const message = {
    sessionId: conversationS as string,
    messageId: "original-turn",
    text: "original",
    model: { ...model },
    initiator: "person" as const,
    start: { channelId: "gateway-conversations", title: "original" },
  }
  const sending = source.send(message)
  await flush()
  expect(gateway.count("create")).toBe(1)
  message.sessionId = conversationB
  message.messageId = "other-turn"
  message.text = "edited"
  message.model.modelId = "other-model"
  message.start = { channelId: "other", title: "edited" }
  created.resolve()
  await sending
  await flush()
  const submission = gateway.calls.find((call) => call.method === "send")!
  expect(submission.args).toEqual([
    conversationS,
    "original",
    [],
    [],
    {
      executionId: "original-turn",
      requestId: expect.any(String),
      expectedSelection: { agent: "claude", model: model.modelId },
    },
  ])
  expect(gateway.live(conversationS)).toBe(1)
  expect(gateway.live(conversationB)).toBe(0)
})

it("PS16: a message with images keeps its words, its images and its conversation while creation awaits", async () => {
  const { gateway, source } = started()
  const created = deferred<void>()
  gateway.once("create", (normal) => created.promise.then(normal))
  const image = {
    id: "i",
    kind: "image" as const,
    name: "shot.png",
    mimeType: "image/png",
    size: 1,
    url: "data:image/png;base64,AQ==",
  }
  const message = {
    sessionId: conversationS as string,
    messageId: "original-turn",
    text: "original",
    images: [image],
    model: { ...model },
    initiator: "person" as const,
    start: { channelId: "gateway-conversations", title: "original" },
  }
  const sending = source.send(message)
  await flush()
  expect(gateway.count("create")).toBe(1)
  message.sessionId = conversationB
  message.messageId = "other-turn"
  message.text = "edited"
  image.mimeType = "image/gif"
  message.images = []
  created.resolve()
  await sending
  await flush()
  const digest = `sha256:${createHash("sha256")
    .update(new Uint8Array([1]))
    .digest("hex")}`
  expect(gateway.calls.find((call) => call.method === "attachmentBegin")?.args).toEqual([
    conversationS,
    { digest, mimeType: "image/png", size: 1 },
  ])
  expect(gateway.calls.find((call) => call.method === "send")?.args).toEqual([
    conversationS,
    "original",
    [{ digest, mimeType: "image/png", size: 1 }],
    [],
    {
      executionId: "original-turn",
      requestId: expect.any(String),
      expectedSelection: { agent: "claude", model: model.modelId },
    },
  ])
  expect(gateway.live(conversationB)).toBe(0)
})

it("takes no upload ticket for an image whose call ended while its bytes were hashed", async () => {
  const gateway = fakeGateway()
  gateway.views.set(conversationS, view(conversationS))
  const { clock, advance } = manualClock()
  const hashed = deferred<string>()
  const source = gatewaySource({
    connect: () => Promise.resolve(gateway.client),
    clock,
    timing,
    imageBytes: { bytes: testImageBytes.bytes, digest: () => hashed.promise },
  })
  const sending = source.send({
    sessionId: conversationS,
    messageId: "m",
    text: "Look",
    images: [
      {
        id: "i",
        kind: "image",
        name: "a.png",
        mimeType: "image/png",
        size: 1,
        url: "data:image/png;base64,AQ==",
      },
    ],
    model,
    initiator: "person",
  })
  const refused = expect(sending).rejects.toMatchObject({ reason: "unavailable" })
  await advance(timing.callMs + 1)
  await refused
  hashed.resolve(`sha256:${"1".repeat(64)}`)
  await flush()
  expect(gateway.count("attachmentBegin")).toBe(0)
  expect(gateway.count("send")).toBe(0)
})

it("refuses a message with images, sending nothing, when composition gave no way to read them", async () => {
  const gateway = fakeGateway()
  const { clock } = manualClock()
  const source = gatewaySource({
    connect: () => Promise.resolve(gateway.client),
    clock,
    timing,
  })
  await expect(
    source.send({
      sessionId: conversationS,
      messageId: "m",
      text: "Look",
      images: [
        {
          id: "i",
          kind: "image",
          name: "a.png",
          mimeType: "image/png",
          size: 1,
          url: "data:,",
        },
      ],
      model,
      initiator: "person",
    }),
  ).rejects.toMatchObject({ reason: "not-supported" })
  expect(gateway.calls).toEqual([])
})

it("keeps input attachments when a fresh desktop source reopens a retained conversation", async () => {
  const gateway = fakeGateway()
  const image = { digest: "a".repeat(64), mimeType: "image/png" as const, size: 2048 }
  const file = { path: "/workspace/quarterly [report].csv" }
  gateway.views.set(
    conversationA,
    view(conversationA, {
      messages: [
        {
          turn: 0,
          executionId: "original-turn",
          userText: "Inspect this.",
          attachments: [image],
          files: [file],
          status: "completed",
          parts: [],
        },
      ],
    }),
  )
  const first = started(gateway)
  const stop = first.follow()
  const original = await first.source.transcript(conversationA)
  stop()
  const reopened = started(gateway)
  const stopReopened = reopened.follow()
  try {
    const restored = await reopened.source.transcript(conversationA)
    expect(restored.sessionId).toBe(conversationA)
    expect(restored.messages[0].parts).toEqual(original.messages[0].parts)
    expect(restored.messages[0].parts).toEqual([
      { kind: "text", text: "Inspect this." },
      {
        kind: "attachments",
        content: [
          { type: "image-reference", ...image },
          { type: "file-reference", ...file },
        ],
      },
    ])
    expect(gateway.count("subscribe")).toBe(2)
  } finally {
    stopReopened()
  }
})

describe("earlier turns", () => {
  const done = (id: string, text: string) => ({
    ...running(id),
    turn: Number(id.replace(/\D/g, "")) - 1,
    userText: `asked ${id}`,
    status: "completed" as const,
    parts: [{ offset: 0, kind: "text" as const, text, toolId: "", noticeId: "" }],
  })
  const ids = (updates: readonly WorkspaceUpdate[]) =>
    transcriptsOf(updates, conversationA)
      .at(-1)
      ?.messages.filter((message) => message.role === "agent")
      .map((message) => messageText(message))
  const latest = (updates: readonly WorkspaceUpdate[]) =>
    transcriptsOf(updates, conversationA).at(-1)
  const readCount = (gateway: ReturnType<typeof started>["gateway"]) =>
    gateway.calls.filter((call) => call.method === "readEarlier").length

  it("reads the turns the reader reached by place, and draws them where they belong", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.earlier.set(conversationA, [
      done("t1", "one"),
      done("t2", "two"),
      done("t3", "three"),
    ])
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [done("t4", "four")],
      }),
    )
    follow()
    await source.transcript(conversationA)
    await flush()
    expect(latest(updates)?.history?.earlier).toBe(true)
    expect(latest(updates)?.unread).toEqual({ runs: [{ from: 0, to: 3 }], heads: [] })
    expect(ids(updates)).toEqual(["four"])
    expect(await source.loadEarlier?.(conversationA, [2])).toBe(true)
    await flush()
    expect(ids(updates)).toEqual(["two", "three", "four"])
    expect(latest(updates)?.unread).toEqual({ runs: [{ from: 0, to: 1 }], heads: [] })
    expect(await source.loadEarlier?.(conversationA, [0])).toBe(true)
    await flush()
    expect(ids(updates)).toEqual(["one", "two", "three", "four"])
    expect(latest(updates)?.history).toBeUndefined()
    expect(latest(updates)?.unread).toBeUndefined()
    // Nothing more to read: nothing is asked.
    const asked = readCount(gateway)
    expect(await source.loadEarlier?.(conversationA, [0, 1])).toBe(false)
    expect(readCount(gateway)).toBe(asked)
  })

  it("reads a stretch in the middle first, the places around it still unread", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.earlier.set(
      conversationA,
      ["one", "two", "three", "four", "five"].map((text, at) => done(`t${at + 1}`, text)),
    )
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [done("t6", "six")],
      }),
    )
    follow()
    await source.transcript(conversationA)
    await flush()
    await source.loadEarlier?.(conversationA, [2])
    await flush()
    expect(ids(updates)).toEqual(["two", "three", "six"])
    expect(latest(updates)?.unread?.runs).toEqual([
      { from: 0, to: 1 },
      { from: 3, to: 5 },
    ])
    expect(
      latest(updates)?.messages.map(
        (message) => message.role === "agent" && message.turn,
      ),
    ).toContain(2)
  })

  it("keeps the turns the view moved on from as the frame before drew them, reading nothing", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.earlier.set(conversationA, [done("t1", "one"), done("t2", "two")])
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [done("t3", "three")],
      }),
    )
    follow()
    await source.transcript(conversationA)
    await flush()
    await source.loadEarlier?.(conversationA, [0, 1])
    await flush()
    expect(ids(updates)).toEqual(["one", "two", "three"])
    const asked = readCount(gateway)
    gateway.earlier.set(conversationA, [
      done("t1", "one"),
      done("t2", "two"),
      done("t3", "three"),
    ])
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "2",
        earlier: true,
        messages: [done("t4", "four"), done("t5", "five")],
      }),
    )
    gateway.publish(conversationA)
    await flush()
    await flush()
    expect(ids(updates)).toEqual(["one", "two", "three", "four", "five"])
    expect(latest(updates)?.history).toBeUndefined()
    expect(readCount(gateway)).toBe(asked)
  })

  it("lets what was read go when the gateway says its place is not in the history", async () => {
    const restore = quiet()
    try {
      const { gateway, source, updates, follow } = started()
      gateway.views.set(
        conversationA,
        view(conversationA, {
          revision: "1",
          earlier: true,
          messages: [done("t4", "four")],
        }),
      )
      follow()
      await source.transcript(conversationA)
      await flush()
      gateway.once("readEarlier", async () => {
        throw rpcCode("invalid_request")
      })
      expect(await source.loadEarlier?.(conversationA, [2])).toBe(false)
      await flush()
      expect(ids(updates)).toEqual(["four"])
      // Turns it will not read are said to be left out, and not asked for again.
      const history = latest(updates)?.history
      expect(history).toMatchObject({ omitted: true })
      expect(history?.earlier).toBeUndefined()
      const asked = readCount(gateway)
      expect(await source.loadEarlier?.(conversationA, [2])).toBe(false)
      expect(readCount(gateway)).toBe(asked)
    } finally {
      restore.mockRestore()
    }
  })

  it.each([true, false])(
    "reads the replacement history when it arrives before the old refusal: %s",
    async (replacementFirst) => {
      const { gateway, source, updates, follow } = started()
      gateway.views.set(
        conversationA,
        view(conversationA, {
          earlier: true,
          messages: [done("t10", "old latest")],
        }),
      )
      const stop = follow()
      try {
        await source.transcript(conversationA)
        await flush()
        const requested = deferred<void>()
        const refuse = deferred<void>()
        gateway.once("readEarlier", async () => {
          requested.resolve()
          await refuse.promise
          throw rpcCode("invalid_request")
        })
        const reading = source.loadEarlier?.(conversationA, [3])
        await requested.promise

        const replace = async () => {
          gateway.incarnation = "history-2"
          gateway.earlier.set(
            conversationA,
            ["one", "two", "three", "four"].map((text, at) => done(`t${at + 1}`, text)),
          )
          gateway.views.set(
            conversationA,
            view(conversationA, {
              earlier: true,
              messages: [done("t5", "replacement latest")],
            }),
          )
          gateway.publish(conversationA)
          await flush()
          expect(ids(updates)).toEqual(["replacement latest"])
        }

        if (replacementFirst) await replace()
        refuse.resolve()
        await reading
        if (!replacementFirst) {
          expect(latest(updates)?.history).toMatchObject({ omitted: true })
          expect(latest(updates)?.unread).toBeUndefined()
          await replace()
        }
        expect(latest(updates)?.unread).toEqual({ runs: [{ from: 0, to: 4 }], heads: [] })
        const asked = readCount(gateway)
        expect(await source.loadEarlier?.(conversationA, [3])).toBe(true)
        expect(readCount(gateway)).toBe(asked + 1)
        expect(ids(updates)).toContain("four")
      } finally {
        stop()
      }
    },
  )

  it("keeps the head of a streaming turn the view now starts partway through", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.earlier.set(conversationA, [done("t1", "one")])
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [done("t2", "two"), { ...done("t3", "abcdef"), status: "running" }],
      }),
    )
    follow()
    await source.transcript(conversationA)
    await flush()
    await source.loadEarlier?.(conversationA, [0])
    await flush()
    const asked = readCount(gateway)
    // The reply grew; the view now starts partway through it.
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "2",
        earlier: true,
        messages: [
          {
            ...done("t3", "defgh"),
            userText: "",
            status: "running",
            startsAt: { part: 0, byte: 3 },
          },
        ],
      }),
    )
    gateway.publish(conversationA)
    await flush()
    await flush()
    expect(ids(updates)).toEqual(["one", "two", "abcdefgh"])
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "3",
        earlier: true,
        messages: [
          {
            ...done("t3", "ghij"),
            userText: "",
            status: "running",
            startsAt: { part: 0, byte: 6 },
          },
        ],
      }),
    )
    gateway.publish(conversationA)
    await flush()
    await flush()
    expect(ids(updates)).toEqual(["one", "two", "abcdefghij"])
    expect(latest(updates)?.unread).toBeUndefined()
    expect(readCount(gateway)).toBe(asked)
  })

  it("drops a page that lands after what was read was let go", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.earlier.set(conversationA, [done("t1", "one"), done("t2", "two")])
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [done("t3", "three")],
      }),
    )
    follow()
    await source.transcript(conversationA)
    await flush()
    let land: (page: unknown) => void = () => {}
    gateway.once("readEarlier", () => new Promise((resolve) => (land = resolve)) as never)
    const reading = source.loadEarlier?.(conversationA, [1])
    await flush()
    gateway.views.set(
      conversationA,
      view(conversationA, { revision: "2", messages: [done("x1", "other")] }),
    )
    gateway.publish(conversationA)
    await flush()
    land({
      conversationId: conversationA,
      messages: [done("t1", "one"), done("t2", "two")],
      tools: [],
      handoffs: [],
      more: false,
      truncated: false,
    })
    expect(await reading).toBe(true)
    await flush()
    expect(ids(updates)).toEqual(["other"])
  })

  it("keeps the read start of a one-message running turn with tools across reapply and later frames", async () => {
    const { gateway, source, updates, follow } = started()
    const tool = (toolId: string) => ({
      executionId: "t5",
      toolId,
      title: `run ${toolId}`,
      kind: "execute" as const,
      status: "completed",
      details: "ok",
      input: "",
    })
    const toolPart = (offset: number, toolId: string) => ({
      offset,
      kind: "tool" as const,
      text: "",
      toolId,
      noticeId: "",
    })
    const piece: ConversationMessage = {
      executionId: "t5",
      turn: 4,
      userText: "",
      attachments: [],
      files: [],
      status: "running",
      startsAt: { part: 1, byte: 0 },
      parts: [toolPart(0, "tool-1")],
    }
    const head: ConversationMessage = {
      executionId: "t5",
      turn: 4,
      userText: "asked t5",
      attachments: [],
      files: [],
      status: "running",
      parts: [toolPart(0, "tool-0")],
    }
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [piece],
        tools: [tool("tool-1")],
      }),
    )
    gateway.once("readEarlier", async () => ({
      conversationId: conversationA,
      messages: [head],
      tools: [tool("tool-0")],
      handoffs: [],
      more: true,
      truncated: false,
    }))
    follow()
    await source.transcript(conversationA)
    await flush()
    expect(latest(updates)?.unread).toEqual({
      runs: [{ from: 0, to: 4 }],
      heads: [4],
      headStarts: { 4: "1:0" },
    })
    expect(await source.loadEarlier?.(conversationA, [4])).toBe(true)
    await flush()
    expect(latest(updates)?.unread).toEqual({
      runs: [{ from: 0, to: 4 }],
      heads: [],
    })
    expect(
      latest(updates)?.messages.some(
        (message) => message.role === "user" && messageText(message) === "asked t5",
      ),
    ).toBe(true)
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "2",
        earlier: true,
        messages: [
          {
            ...piece,
            parts: [toolPart(0, "tool-1"), toolPart(1, "tool-2")],
          },
        ],
        tools: [tool("tool-1"), tool("tool-2")],
      }),
    )
    gateway.publish(conversationA)
    await flush()
    expect(latest(updates)?.unread).toEqual({
      runs: [{ from: 0, to: 4 }],
      heads: [],
    })
  })

  it("reports false from loadEarlier when applying the page leaves the same place unread", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [done("t5", "five")],
      }),
    )
    gateway.once("readEarlier", async () => ({
      conversationId: conversationA,
      messages: [done("t2", "two")],
      tools: [],
      handoffs: [],
      more: true,
      truncated: false,
    }))
    follow()
    await source.transcript(conversationA)
    await flush()
    expect(latest(updates)?.unread).toEqual({
      runs: [{ from: 0, to: 4 }],
      heads: [],
    })
    expect(await source.loadEarlier?.(conversationA, [3])).toBe(false)
    await flush()
    expect(latest(updates)?.unread?.runs).toContainEqual({ from: 2, to: 4 })
  })

  it("reports true from loadEarlier when a concurrent live frame shifts startsAt while the read is in flight", async () => {
    const { gateway, source, follow } = started()
    const tool = (toolId: string) => ({
      executionId: "t5",
      toolId,
      title: `run ${toolId}`,
      kind: "execute" as const,
      status: "completed",
      details: "ok",
      input: "",
    })
    const toolPart = (offset: number, toolId: string) => ({
      offset,
      kind: "tool" as const,
      text: "",
      toolId,
      noticeId: "",
    })
    const pieceAt = (part: number, toolId: string): ConversationMessage => ({
      executionId: "t5",
      turn: 4,
      userText: "",
      attachments: [],
      files: [],
      status: "running",
      startsAt: { part, byte: 0 },
      parts: [toolPart(0, toolId)],
    })
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "1",
        earlier: true,
        messages: [pieceAt(1, "tool-1")],
        tools: [tool("tool-1")],
      }),
    )
    const release = deferred<void>()
    gateway.once("readEarlier", async () => {
      await release.promise
      return {
        conversationId: conversationA,
        messages: [
          {
            executionId: "t5",
            turn: 4,
            userText: "asked t5",
            attachments: [],
            files: [],
            status: "running",
            parts: [toolPart(0, "tool-0")],
          },
        ],
        tools: [tool("tool-0")],
        handoffs: [],
        more: true,
        truncated: false,
      }
    })
    follow()
    await source.transcript(conversationA)
    await flush()
    const reading = source.loadEarlier?.(conversationA, [4])
    await flush()
    gateway.views.set(
      conversationA,
      view(conversationA, {
        revision: "2",
        earlier: true,
        messages: [pieceAt(2, "tool-2")],
        tools: [tool("tool-2")],
      }),
    )
    gateway.publish(conversationA)
    await flush()
    release.resolve()
    expect(await reading).toBe(true)
  })
})

describe("RUNUPD-002: each agent's runtime status, followed", () => {
  const runtimes = (updates: readonly WorkspaceUpdate[]) =>
    updates.flatMap((update) => (update.kind === "runtimes" ? [update.runtimes] : []))
  const claude = (generation: number, state: "missing" | "ready") => ({
    agent: "claude",
    state,
    provisional: false,
    pinned: false,
    generation,
  })

  it("tells the window a status published within one snapshot, and replays it to a late listener", async () => {
    const { gateway, source, updates, follow } = started()
    gateway.agentsCatalog = { ...fixtureListing, runtimes: [claude(1, "missing")] }
    follow()
    await source.index()
    await flush()
    gateway.agentsCatalog = { ...fixtureListing, runtimes: [claude(2, "ready")] }
    await flush()
    expect(runtimes(updates).at(-1)).toEqual({
      gatewayEpoch: fixtureListing.gatewayEpoch,
      statuses: [claude(2, "ready")],
    })
    const late: WorkspaceUpdate[] = []
    const stop = source.subscribe((update) => late.push(update))
    expect(runtimes(late)).toEqual([
      { gatewayEpoch: fixtureListing.gatewayEpoch, statuses: [claude(2, "ready")] },
    ])
    stop()
  })
})

describe("the subscription after a model receipt", () => {
  const sessionId = conversationA
  const a = { ...model, agent: "claude" }
  const native = { ...a, modelId: "claude-sonnet-5" }
  const switched = { agent: "codex", provider: "openai", modelId: "gpt-6-astra" }
  const message = { sessionId, initiator: "person" as const, messageId: "m" }
  const frame = (selection: typeof a, busy = false) =>
    view(sessionId, {
      model: selection.modelId,
      runtime: runtime(selection.modelId, selection.agent),
      messages: busy ? [running()] : [],
    })
  const expected = (target: typeof a) => ({
    expectedSelection: { agent: target.agent, model: target.modelId },
  })
  async function chat(busy = false) {
    const { gateway, source, advance } = started()
    const subscribe = gateway.client.subscriptions.view
    const views = vi.spyOn(gateway.client.subscriptions, "view")
    gateway.agentsCatalog = fixtureListing
    gateway.rows.set(sessionId, row(sessionId))
    gateway.views.set(sessionId, frame(a, busy))
    const store = testStore(source)
    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    await source.transcript(sessionId)
    await flush()
    const pick = (model: typeof a) => store.dispatch(changeModel({ sessionId, model }))
    const send = (text: string) =>
      store.dispatch(sendMessage({ ...message, messageId: text, text }))
    const retry = () => store.dispatch(resendMessage(message))
    const shown = () => selectNextModel(store.getState(), sessionId)
    const submit = () => gateway.calls.filter((call) => call.method === "send")
    const commit = (selection: typeof a) => gateway.views.set(sessionId, frame(selection))
    const publish = async (selection: typeof a) => {
      commit(selection)
      gateway.publish(sessionId)
      await flush()
    }
    return {
      gateway,
      source,
      store,
      subscribe,
      views,
      advance,
      pick,
      send,
      retry,
      shown,
      submit,
      commit,
      publish,
    }
  }

  it("[MODEL-080|test|retry-invalid-snapshot-keeps-queue] rejects the idle subscription frame before publishing it to a waiting sibling", async () => {
    const { gateway, source, store, pick, send, retry, submit } = await chat(true)
    gateway.once("send", async () => {
      throw rpcCode("selection_changed", "no")
    })
    expect(await send("m")).toBe("refused")
    pick(switched)
    expect(await send("sibling")).toBe("waiting")
    const before = store.getState().workspace
    gateway.views.set(sessionId, view(sessionId))
    expect(await retry()).toBe("unknown")
    await flush()
    expect(store.getState().workspace.transcripts[sessionId]).toBe(
      before.transcripts[sessionId],
    )
    expect(store.getState().workspace.outbox[sessionId]).toBe(before.outbox[sessionId])
    expect(gateway.count("setModel") + gateway.count("switchAgent")).toBe(0)
    expect(submit()).toHaveLength(1)
    source.dispose()
  })

  it("projects the runtime pair while the previous summary is still visible", async () => {
    const { store, source, shown, publish } = await chat()
    const pairs: unknown[] = []
    const stop = store.subscribe(() => {
      const state = store.getState().workspace
      if (
        state.transcripts[sessionId]?.agent === switched.agent &&
        state.sessions[sessionId]?.model.modelId === a.modelId
      )
        pairs.push({ shown: shown(), selection: viewSelection(state, sessionId) })
    })
    await publish(switched)
    stop()
    expect(pairs.length).toBeGreaterThan(0)
    for (const pair of pairs)
      expect(pair).toEqual({
        shown: { provider: switched.provider, modelId: switched.modelId },
        selection: { agent: switched.agent, modelId: switched.modelId },
      })
    source.dispose()
  })

  describe.each([
    { method: "setModel", b: native, c: switched },
    { method: "switchAgent", b: switched, c: native },
  ] as const)("$method", ({ method, b, c }) => {
    it.each(["refused", "refused before C is visible", "completed"])(
      "[MODEL-080|test|queued-pickless-inherits-selection] keeps C until explicit retry after the first submission is %s",
      async (outcome) => {
        const { gateway, source, store, pick, send, submit, publish, commit, shown } =
          await chat(true)
        pick(b)
        expect(await send("first")).toBe("waiting")
        const text = "Written for B"
        expect(await store.dispatch(sendMessage({ ...message, text }))).toBe("waiting")
        if (outcome !== "completed") {
          gateway.once(method, async (apply) => {
            const receipt = apply()
            if (outcome === "refused") commit(c)
            return receipt
          })
          gateway.once("send", async () => {
            commit(c)
            throw rpcCode("selection_changed", "no")
          })
        } else {
          gateway.once("send", async (accept) => {
            const receipt = accept()
            gateway.views.set(sessionId, {
              ...frame(c),
              messages: [{ ...running("first"), status: "completed" }],
            })
            gateway.publish(sessionId)
            await flush()
            return receipt
          })
        }
        await publish(a)
        await settle(150)
        expect(gateway.count("setModel") + gateway.count("switchAgent")).toBe(1)
        const visible = outcome === "refused before C is visible" ? b : c
        expect(shown()).toEqual({ provider: visible.provider, modelId: visible.modelId })
        expect(submit().map((call) => call.args[4])).toMatchObject([expected(b)])
        const follower = store
          .getState()
          .workspace.outbox[sessionId].find((row) => row.id === message.messageId)!
        expect(messageText(follower)).toBe(text)
        expect(follower).toMatchObject({
          selection: { agent: b.agent, modelId: b.modelId },
          delivery: { state: "failed", diagnostic: { code: "selection_changed" } },
        })
        expect(follower.attempt).toBeUndefined()
        const before = gateway.calls.length
        expect(await store.dispatch(resendMessage(message))).toBe("sent")
        expect(
          gateway.calls
            .slice(before)
            .map((call) => call.method)
            .filter((name) =>
              ["subscribe", "setModel", "switchAgent", "send"].includes(name),
            ),
        ).toEqual(["subscribe", "switchAgent", "subscribe", "send"])
        expect(submit()[1].args[1]).toBe(text)
        expect(submit()[1].args[4]).toMatchObject({
          executionId: message.messageId,
          ...expected(b),
        })
        source.dispose()
      },
    )

    it("[MODEL-080|test|repick-while-waiting] honors a deliberate queued return to A", async () => {
      const { gateway, source, pick, send, submit, publish, shown } = await chat(true)
      pick(b)
      expect(await send("first")).toBe("waiting")
      pick(a)
      expect(await send("back to A")).toBe("waiting")
      await publish(a)
      await settle(150)
      expect(gateway.count(method)).toBe(2)
      expect(shown()).toEqual(model)
      expect(submit().map((call) => call.args[4])).toMatchObject([
        expected(b),
        expected(a),
      ])
      source.dispose()
    })

    it.each(["view", "receipt"])(
      "[MODEL-080|test|repick-while-waiting] holds a queued repick until the snapshot with %s first",
      async (first) => {
        const { gateway, source, store, pick, send, submit, publish, shown } =
          await chat(true)
        pick(b)
        expect(await send("first")).toBe("waiting")
        pick(c)
        expect(await send("second")).toBe("waiting")
        const snapshot = deferred()
        const opened = deferred()
        gateway.once(method, async (apply) => {
          const receipt = apply()
          if (first === "view") await publish(b)
          return receipt
        })
        gateway.once("subscribe", async (normal) => {
          opened.resolve()
          await snapshot.promise
          return normal()
        })
        await publish(a)
        await opened.promise
        expect(submit()).toEqual([])
        expect(gateway.count("setModel") + gateway.count("switchAgent")).toBe(1)
        expect(store.getState().workspace.modelChoices[sessionId]?.state).toBe("asking")
        expect(shown()).toEqual({ provider: c.provider, modelId: c.modelId })
        snapshot.resolve()
        await settle(150)
        expect(
          gateway.calls
            .filter(({ method }) => method === "switchAgent" || method === "setModel")
            .map(({ method }) => method),
        ).toEqual([method, "switchAgent"])
        expect(submit().map((call) => call.args[4])).toMatchObject([
          expected(b),
          expected(c),
        ])
        expect(store.getState().workspace.modelChoices[sessionId]).toBeUndefined()
        source.dispose()
      },
    )

    it.each([
      "C before B",
      "B before C",
      "B then silent C",
      "B back to A",
      "B then repeated A",
      "B already visible",
      "B receipt first",
    ])("routes from a fresh subscription with %s", async (order) => {
      const {
        gateway,
        source,
        store,
        views,
        pick,
        send,
        commit,
        publish,
        shown,
        submit,
      } = await chat()
      const initial = store.getState().workspace.transcripts[sessionId]
      const before = subscribesOf(gateway, sessionId).length
      const stale = views.mock.calls[0][1]
      const latest =
        order === "B before C" || order === "B then silent C"
          ? c
          : order === "B back to A" || order === "B then repeated A"
            ? a
            : b
      gateway.once(method, async (apply) => {
        if (order === "C before B") await publish(c)
        const receipt = apply()
        if (
          order === "B before C" ||
          order === "B already visible" ||
          order === "B then repeated A"
        )
          await publish(latest)
        else commit(latest)
        return receipt
      })
      pick(b)
      expect(await send("m")).toBe("sent")
      expect(subscribesOf(gateway, sessionId).slice(before)).toEqual([{}])
      expect(gateway.count("read")).toBe(0)
      if (latest === a) {
        expect(initial?.model).toEqual(model)
        expect(store.getState().workspace.transcripts[sessionId]).toBe(initial)
      }
      stale.view({ cursor: gateway.cursor(sessionId), view: frame(latest === c ? a : c) })
      expect(shown()).toEqual({ provider: latest.provider, modelId: latest.modelId })
      expect(await send("follow")).toBe("sent")
      expect(submit().map((call) => call.args[4])).toMatchObject([
        expected(b),
        expected(latest),
      ])
      expect(gateway.count("setModel") + gateway.count("switchAgent")).toBe(1)
      source.dispose()
    })

    it("keeps C when it follows fresh B before the receipt continuation resumes", async () => {
      const { gateway, source, subscribe, views, pick, send, submit, shown, commit } =
        await chat()
      views.mockImplementationOnce((id, handlers, options) =>
        subscribe(
          id,
          {
            ...handlers,
            view: (fresh) => {
              handlers.view(fresh)
              commit(c)
              handlers.view({ cursor: gateway.cursor(sessionId), view: frame(c) })
            },
          },
          options,
        ),
      )
      pick(b)
      expect(await send("m")).toBe("sent")
      expect(shown()).toEqual({ provider: c.provider, modelId: c.modelId })
      expect(await send("follow")).toBe("sent")
      expect(submit().map((call) => call.args[4])).toMatchObject([
        expected(b),
        expected(c),
      ])
      source.dispose()
    })

    it("replays a lost receipt after C with the original attempt and reads C", async () => {
      const { gateway, source, pick, send, retry, publish, shown, submit } = await chat()
      let receipt: unknown
      gateway.once(method, async (apply) => {
        receipt = apply()
        throw new NessaConnectionClosedError(1006, "")
      })
      pick(b)
      expect(await send("m")).toBe("unknown")
      await publish(c)
      gateway.once(method, async () => receipt)
      expect(await retry()).toBe("sent")
      const requests = gateway.calls.filter((call) => call.method === method)
      expect(requests).toHaveLength(2)
      expect(requests[1]).toEqual(requests[0])
      expect(shown()).toEqual({ provider: c.provider, modelId: c.modelId })
      expect(submit().map((call) => call.args[4])).toMatchObject([expected(b)])
      source.dispose()
    })

    it.each(["timeout", "refusal", "missing pair"])(
      "retries the snapshot after %s without repeating an applied change",
      async (failure) => {
        const {
          gateway,
          source,
          store,
          advance,
          pick,
          send,
          retry,
          submit,
          commit,
          shown,
        } = await chat()
        const stalled = deferred()
        gateway.once("subscribe", async (normal) => {
          if (failure === "timeout") await stalled.promise
          if (failure === "refusal") throw rpcCode("unavailable")
          if (failure === "missing pair") gateway.views.set(sessionId, view(sessionId))
          return normal()
        })
        pick(b)
        const pending = send("m")
        if (failure === "timeout") {
          await advance(timing.callMs)
          stalled.resolve()
        }
        expect(await pending).not.toBe("sent")
        expect(submit()).toEqual([])
        expect(store.getState().workspace.modelChoices[sessionId]?.state).toBe(
          "refresh-required",
        )
        const [failed] = store.getState().workspace.outbox[sessionId]
        expect(failed.delivery).toMatchObject({ state: "failed", selectionApplied: true })
        expect(failed.attempt).toBeUndefined()
        commit(c)
        const before = subscribesOf(gateway, sessionId).length
        expect(await retry()).toBe("sent")
        expect(subscribesOf(gateway, sessionId).slice(before)).toEqual([{}])
        expect(gateway.count("setModel") + gateway.count("switchAgent")).toBe(1)
        expect(submit().map((call) => call.args[4])).toMatchObject([expected(b)])
        expect(shown()).toEqual({ provider: c.provider, modelId: c.modelId })
        source.dispose()
      },
    )
  })
})
