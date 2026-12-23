// @vitest-environment jsdom
/**
 * Composition registers the sample widget plugin only beside the sample
 * workspace, whose session its widgets belong to, and the fixture MCP App
 * there only where apps are drawn; a window on another source starts with
 * the plugins it is given, and two under one id stop it. With a gateway,
 * real servers' apps are registered as the views name them.
 */
import type {
  AgentsApi,
  AuthApi,
  GithubApi,
  VoiceApi,
  CredentialApi,
  ClientFiles,
  ClientGroups,
  McpServersApi,
  PairingApi,
} from "@nessa/client/internal"
import { answeringClient, losing } from "@nessa/client/testing"
import { describe, expect, it, vi } from "vitest"
import type { AgentsDescribeResult } from "@nessa/client/internal"
import described from "../../protocol/defaults/agents-described.json"
import { agentChoices, learnAgents } from "../onboarding/model/onboarding"
import { sampleWorkspace } from "./sample-workspace"
import { createDesktopDependencies } from "./dependencies"
import { subagentsPluginId } from "./subagents"
import { appPluginId, WidgetRegistryError } from "./widgets"
import { fixtureServer, samplePlugin, samplePluginId } from "./widgets/sample"
import { deferred, fakeGateway, view } from "./workspace/adapters/gateway/fake-gateway"
import { defaultGatewayTiming, qualifyEntityId } from "./workspace"
import { sampleAppSession } from "./workspace/sample"
import { fakeSource } from "./workspace/testing"

/** What a fake client holds for Settings' servers: nothing these tests ask of it. */
const undescribed = {
  "agents.describe": () => {
    throw losing()
  },
}
const settingsParts = {
  calls: answeringClient(undescribed).calls,
  files: {} as ClientFiles,
  mcpServers: {} as McpServersApi,
  pairing: {} as PairingApi,
  credentials: {} as CredentialApi,
  auth: {} as AuthApi,
  github: {} as GithubApi,
  voice: {} as VoiceApi,
  vault: {} as import("@nessa/client/internal").VaultApi,
  docs: {} as import("@nessa/client/internal").DocsApi,
  copies: {} as import("@nessa/client/internal").CopiesApi,
  library: {} as import("@nessa/client/internal").LibraryApi,
  // The Devices page is not opened here.
  devices: {} as import("@nessa/client/internal").DevicesApi,
  boat: {} as import("@nessa/client/internal").BoatApi,
  agent37: {} as import("@nessa/client/internal").Agent37Api,
  compute: {} as import("@nessa/client/internal").ComputeApi,
  cloud: {} as import("@nessa/client/internal").CloudApi,
  remote: {} as import("@nessa/client/internal").RemoteApi,
  replyStyle: {} as import("@nessa/client/internal").ReplyStyleApi,
  apps: {} as import("@nessa/client/internal").AppsApi,
  artifacts: {} as import("@nessa/client/internal").NessaClient["artifacts"],
  agents: {
    list: () => Promise.resolve(fakeGateway().agentsCatalog),
  } as unknown as AgentsApi,
  // Settings › Teams is not opened here.
  groups: {} as import("@nessa/client/internal").GroupApi,
  people: {} as import("@nessa/client/internal").PeopleApi,
  org: {} as import("@nessa/client/internal").OrgApi,
  enterprise: {} as import("@nessa/client/internal").EnterpriseApi,
  issues: {} as import("@nessa/client/internal").IssueApi,
  agentAccounts: {} as import("@nessa/client/internal").AgentAccountsApi,
}

describe("the window's widget plugins", () => {
  it("are the sample plugin's while the sample workspace is in use", () => {
    const { widgets, subagents } = createDesktopDependencies({ sample: sampleWorkspace })
    expect(widgets.natives().map((plugin) => plugin.id)).toEqual([
      samplePluginId,
      subagentsPluginId,
    ])
    expect(subagents.forSession("other")).toEqual({
      kind: "ready",
      subagents: [],
      unreadable: [],
    })
  })

  it("refuse a window with no workspace, gateway or sample", () => {
    expect(() => createDesktopDependencies()).toThrow(/sample workspace/)
  })

  it("are none of the samples' on another source", () => {
    const { widgets, subagents } = createDesktopDependencies({ workspace: fakeSource() })
    expect(widgets.natives()).toEqual([])
    expect(widgets.plugin(samplePluginId)).toBeUndefined()
    expect(widgets.plugin(subagentsPluginId)).toBeUndefined()
    expect(subagents.forSession("a")).toEqual({ kind: "unread" })
  })

  it("are the ones composition names, and two under one id stop the window", () => {
    const named = samplePlugin("a")
    const { widgets } = createDesktopDependencies({
      workspace: fakeSource(),
      widgets: [named],
    })
    expect(widgets.natives()).toEqual([named])
    expect(() =>
      createDesktopDependencies({ workspace: fakeSource(), widgets: [named, named] }),
    ).toThrow(WidgetRegistryError)
  })

  it("register the fixture MCP App beside the sample workspace, only where apps are drawn", () => {
    const fixtureApp = appPluginId(fixtureServer)
    expect(
      createDesktopDependencies({ sample: sampleWorkspace }).widgets.plugin(fixtureApp),
    ).toBeUndefined()
    const { widgets } = createDesktopDependencies({
      sample: sampleWorkspace,
      apps: { sandbox: undefined, platform: "web" },
    })
    expect(widgets.plugin(fixtureApp)).toMatchObject({
      kind: "app",
      server: fixtureServer,
    })
    expect(
      createDesktopDependencies({
        workspace: fakeSource(),
        apps: { sandbox: undefined, platform: "web" },
      }).widgets.plugin(fixtureApp),
    ).toBeUndefined()
  })

  it("register a real server's app as the gateway's source reads it, only given apps (#384)", async () => {
    const apps = { sandbox: undefined, platform: "web" } as const
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps,
    })
    expect(widgets.plugin(appPluginId("mcptest"))).toBeUndefined()
    await workspace.transcript(conversation)
    expect(widgets.plugin(appPluginId("mcptest"))).toMatchObject({
      kind: "app",
      server: "mcptest",
    })

    // Without apps, the same view registers none.
    const undrawn = gatewayWithApp()
    const plain = createDesktopDependencies({ gateway: undrawn.connect })
    await plain.workspace.transcript(conversation)
    expect(plain.widgets.plugin(appPluginId("mcptest"))).toBeUndefined()

    // Beside a named source, the gateway is not asked at all.
    const ignored = gatewayWithApp()
    const named = createDesktopDependencies({
      workspace: fakeSource(),
      gateway: ignored.connect,
      apps,
    })
    await named.workspace.index()
    expect(ignored.connects()).toBe(0)
    expect(named.widgets.plugin(appPluginId("mcptest"))).toBeUndefined()
  })

  it("give a real server's app mount ids of the protocol's form, whatever ids the workspace is given", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      newId: () => "id-1",
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const plugin = widgets.plugin(appPluginId("mcptest"))
    expect(plugin?.kind).toBe("app")
    if (plugin?.kind !== "app") return
    expect(plugin.ports.newId()).toMatch(
      /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/,
    )
  })

  it("make a real server's app's calls on the client the source holds", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const plugin = widgets.plugin(appPluginId("mcptest"))
    if (plugin?.kind !== "app") throw new Error("no app plugin")
    const app = { executionId: "run", toolId: "call-1", instanceId: "mount" }
    await plugin.ports.server.release({ sessionId: conversation, server: "mcptest", app })
    expect(drawn.released).toEqual([
      [
        { conversationId: conversation, app },
        {
          requestId: expect.stringMatching(
            /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/,
          ),
        },
      ],
    ])
    // One connection: the app was asked on the client its conversation is followed on.
    expect(drawn.connects()).toBe(1)
  })

  it("make an app's tool call through the source, which follows its conversation again for the call (#436)", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const stop = workspace.subscribe(() => {})
    const plugin = widgets.plugin(appPluginId("mcptest"))
    if (plugin?.kind !== "app") throw new Error("no app plugin")
    const app = { executionId: "run", toolId: "call-1", instanceId: "mount" }
    // Let go (a frame too large to send): only the app's call follows it again.
    drawn.letGo()
    expect(drawn.subscribes()).toBe(1)
    const call = plugin.ports.server.callTool(
      { sessionId: conversation, server: "mcptest", app },
      "app_delete_row",
      {},
    )
    await settled()
    expect(drawn.subscribes()).toBe(2)
    drawn.called.resolve({ resultJson: '{"content":[]}' })
    await call
    stop()
  })

  it("D18 (#390): send an app's message through the source, which follows its conversation; a context follows nothing", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const stop = workspace.subscribe(() => {})
    const plugin = widgets.plugin(appPluginId("mcptest"))
    if (plugin?.kind !== "app") throw new Error("no app plugin")
    const port = plugin.ports.conversation
    if (!port) throw new Error("no conversation port")
    const address = {
      sessionId: conversation,
      server: "mcptest",
      app: { executionId: "run", toolId: "call-1", instanceId: "mount" },
    }
    drawn.letGo()
    // A context waits on nobody: while the gateway has not answered it, as
    // after, it follows nothing.
    const given = port.updateModelContext(
      address,
      { content: [{ type: "text", text: "Showing April" }] },
      new AbortController().signal,
    )
    await settled()
    expect(drawn.contexts).toEqual([
      [
        {
          conversationId: conversation,
          app: address.app,
          server: "mcptest",
          text: "Showing April",
        },
        undefined,
      ],
    ])
    drawn.contexted.resolve({ requestId: "request", applied: true })
    expect(await given).toEqual({ kind: "ok", result: {} })
    expect(drawn.subscribes()).toBe(1)
    // A message waits on the person's review there: its conversation is followed again.
    const sent = port.sendMessage(address, [{ type: "text", text: "Plot May" }])
    await settled()
    expect(drawn.subscribes()).toBe(2)
    drawn.messaged.resolve({ executionId: "turn" })
    expect(await sent).toEqual({ kind: "ok", result: {} })
    stop()
  })

  it("D-J (#390): give the fixture app a conversation beside the sample workspace, where its message lands written by it", async () => {
    const { workspace, widgets } = createDesktopDependencies({
      sample: sampleWorkspace,
      apps: { sandbox: undefined, platform: "web" },
    })
    const plugin = widgets.plugin(appPluginId(fixtureServer))
    if (plugin?.kind !== "app") throw new Error("no fixture app plugin")
    const port = plugin.ports.conversation
    if (!port) throw new Error("no conversation port")
    const address = {
      sessionId: sampleAppSession,
      server: fixtureServer,
      app: { executionId: "e", toolId: "t", instanceId: "mount" },
    }
    expect(
      await port.sendMessage(address, [{ type: "text", text: "Plot May next to April" }]),
    ).toEqual({ kind: "ok", result: {} })
    const transcript = await workspace.transcript(sampleAppSession)
    expect(transcript.messages.at(-1)).toMatchObject({
      role: "user",
      parts: [{ kind: "text", text: "Plot May next to April" }],
      app: { server: fixtureServer, tool: "show_fixture" },
    })
    // Its agent is at work now: another is refused, and adds nothing.
    expect(
      (await port.sendMessage(address, [{ type: "text", text: "Again" }])).kind,
    ).toBe("refused")
    expect((await workspace.transcript(sampleAppSession)).messages).toHaveLength(
      transcript.messages.length,
    )
    // The sample has no model: a context is refused, never answered as taken.
    expect(
      await port.updateModelContext(address, {}, new AbortController().signal),
    ).toEqual({
      kind: "refused",
      reason: "The sample has no model to give context to",
    })
  })

  it("leave the fixture app out beside a gateway, whose servers' apps it could stand in for", () => {
    const { widgets } = createDesktopDependencies({
      gateway: gatewayWithApp().connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    expect(widgets.plugin(appPluginId(fixtureServer))).toBeUndefined()
  })
})

const conversation = "0b9a3c1e-5d2f-4a7b-8c6d-1e2f3a4b5c6d"

/** Lets the promises already on their way settle. */
const settled = async () => {
  for (let i = 0; i < 20; i++) await Promise.resolve()
}

function gatewayWithApp() {
  const gateway = fakeGateway()
  gateway.views.set(
    conversation,
    view(conversation, {
      tools: [
        {
          executionId: "run",
          toolId: "call-1",
          title: "show_chart",
          kind: "other",
          status: "running",
          details: "",
          input: "",
          nativeHooks: "off",
          mcp: {
            server: "mcptest",
            tool: "show_chart",
            resourceUri: "ui://t/chart.html",
          },
        },
      ],
    }),
  )
  const released: unknown[][] = []
  const contexts: unknown[][] = []
  // Each tool call, message and context waits until the test answers it.
  const called = deferred<unknown>()
  const messaged = deferred<unknown>()
  const contexted = deferred<unknown>()
  const plugins = {
    releaseMcpApp: (...args: unknown[]) => {
      released.push(args)
      return Promise.resolve()
    },
    callMcpAppTool: () => called.promise,
    sendMcpAppMessage: () => messaged.promise,
    setMcpAppModelContext: (...args: unknown[]) => {
      contexts.push(args)
      return contexted.promise
    },
  } as unknown as ClientGroups["plugins"]
  const { client } = gateway
  let connects = 0
  return {
    released,
    contexts,
    called,
    messaged,
    contexted,
    subscribes: () => gateway.count("subscribe"),
    /** The gateway ends the conversation's subscription for good: the window lets it go. */
    letGo: () => gateway.end(conversation, { reason: "too_large" }),
    connects: () => connects,
    connect: () => {
      connects++
      return Promise.resolve({
        chat: client.chat,
        subscriptions: client.subscriptions,
        conversationList: client.conversationList,
        get connectionState() {
          return client.connectionState
        },
        onConnectionStateChange: client.onConnectionStateChange,
        on: client.on,
        close: client.close,
        ...settingsParts,
        calls: { ...fixtureCalls(client), plugins },
      })
    },
  }
}

function fixtureCalls(
  client: ReturnType<typeof fakeGateway>["client"],
  calls: ReturnType<typeof answeringClient>["calls"] = settingsParts.calls,
) {
  return {
    ...calls,
    ...client.calls,
    agents: { ...calls.agents, ...client.calls.agents },
    projects: { ...calls.projects, ...client.calls.projects },
    connection: { ...calls.connection, ...client.calls.connection },
    organization: { ...calls.organization, ...client.calls.organization },
    sessions: { ...calls.sessions, ...client.calls.sessions },
    window: { ...calls.window, ...client.calls.window },
  }
}

describe("the window's workspace", () => {
  it("CATALOG-020: names the agents the sample workspace lists models for", () => {
    learnAgents({ ...(described as AgentsDescribeResult), agents: [] })
    createDesktopDependencies({ sample: sampleWorkspace })
    expect(agentChoices().map((choice) => choice.id)).toEqual(
      (described as AgentsDescribeResult).agents.map((agent) => agent.name),
    )
  })

  it("rebinds idle terminal panes when their workspace adopts a replacement client", async () => {
    const local = fakeGateway()
    const first = fakeGateway()
    const replacement = fakeGateway()
    const fit = { cols: 80, rows: 24 }
    const { terminal } = await first.client.calls.window.openTerminal(fit, {
      requestId: "first-term",
    })
    const firstAttach = vi.spyOn(first.client.calls.window, "attachTerminal")
    const replacementList = vi
      .spyOn(replacement.client.calls.window, "listTerminals")
      .mockResolvedValue({ terminals: [terminal] })
    const replacementAttach = vi
      .spyOn(replacement.client.calls.window, "attachTerminal")
      .mockResolvedValue({})
    const replacementFocus = vi
      .spyOn(replacement.client.calls.window, "focusTerminal")
      .mockResolvedValue({})
    const connectRemote = vi
      .fn()
      .mockResolvedValueOnce({
        ...first.client,
        productSession: { gatewayId: "cloud-1" },
      })
      .mockResolvedValueOnce({
        ...replacement.client,
        productSession: { gatewayId: "cloud-1" },
      })
    const newId = vi.fn(() => "desktop-view")
    const { gatewayRegistry, terminals, workspace } = createDesktopDependencies({
      gateway: async () => ({
        ...local.client,
        ...settingsParts,
        calls: fixtureCalls(local.client),
      }),
      gatewayStore: { read: () => [], write: () => {} },
      connectRemote,
      newId,
    })
    if (!gatewayRegistry || !terminals) throw new Error("missing desktop gateway")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: "test",
    })
    const terminalId = qualifyEntityId("cloud-1", terminal.terminalId)
    const listed = vi.fn()
    const stopWorkspace = workspace.subscribe(() => {})
    const stop = terminals.follow(listed)
    await vi.waitFor(() =>
      expect(listed).toHaveBeenLastCalledWith([
        expect.objectContaining({ id: terminalId }),
      ]),
    )
    const view = terminals.view(terminalId)
    view.focus(fit)
    await vi.waitFor(() => expect(firstAttach).toHaveBeenCalledTimes(1))

    vi.useFakeTimers()
    try {
      first.setState({ status: "closed", error: new Error("retry exhausted") })
      await vi.advanceTimersByTimeAsync(defaultGatewayTiming.retryMs)
    } finally {
      vi.useRealTimers()
    }
    await vi.waitFor(() => expect(replacementFocus).toHaveBeenCalledTimes(1))
    expect(newId).toHaveBeenCalledTimes(1)
    expect(connectRemote).toHaveBeenCalledTimes(2)
    expect(replacementList).toHaveBeenCalledTimes(1)
    expect(replacementAttach).toHaveBeenCalledExactlyOnceWith({
      terminalId: terminal.terminalId,
      viewId: "desktop-view",
      ...fit,
    })
    view.release()
    stop()
    stopWorkspace()
    await settled()
    gatewayRegistry.dispose()
  })

  it("[MODEL-080|test|answer-delivery] checks the original decision on the chat's own gateway", async () => {
    const askId = "c".repeat(32)
    const local = fakeGateway()
    const remote = fakeGateway()
    const decisionsHeld = () =>
      answeringClient({
        ...undescribed,
        "conversation.decisions": () => ({ decisions: [], complete: true }),
        "conversation.pauseAutoPick": () => ({ applied: true }),
      })
    const localCalls = decisionsHeld()
    const remoteCalls = decisionsHeld()
    const { gatewayRegistry, decisions } = createDesktopDependencies({
      gateway: async () => ({
        ...local.client,
        ...settingsParts,
        calls: localCalls.calls,
      }),
      gatewayStore: { read: () => [], write: () => {} },
      connectRemote: async () => ({
        ...remote.client,
        calls: remoteCalls.calls,
        productSession: { gatewayId: "cloud-1" },
        files: { ...settingsParts.files, read: async () => new Blob() },
      }),
    })
    if (!gatewayRegistry || !decisions) throw new Error("missing decision source")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: "test",
    })
    const chat = qualifyEntityId("cloud-1", conversation)
    await decisions.decisions(chat)
    await decisions.pauseAutoPick(chat, askId, true)
    const decisionCalls = ({ asked }: typeof localCalls) =>
      asked.filter(({ method }) =>
        ["conversation.decisions", "conversation.pauseAutoPick"].includes(method),
      )
    expect(decisionCalls(remoteCalls)).toEqual([
      { method: "conversation.decisions", params: { conversationId: conversation } },
      {
        method: "conversation.pauseAutoPick",
        params: { conversationId: conversation, askId, paused: true },
      },
    ])
    expect(decisionCalls(localCalls)).toEqual([])
    await decisions.decisions(conversation)
    const own = [
      { method: "conversation.decisions", params: { conversationId: conversation } },
    ]
    expect(decisionCalls(localCalls)).toEqual(own)
    await gatewayRegistry.remove("cloud-1")
    await expect(decisions.decisions(chat)).rejects.toThrow()
    expect(decisionCalls(localCalls)).toEqual(own)
    gatewayRegistry.dispose()
  })

  it("reads held attachments from the conversation's owning gateway", async () => {
    const local = fakeGateway()
    const remote = fakeGateway()
    const localBytes = new Blob(["local"])
    const remoteBytes = new Blob(["remote"])
    const localFetch = vi.fn(async () => localBytes)
    const remoteFetch = vi.fn(async () => remoteBytes)
    const { gatewayRegistry, heldFiles } = createDesktopDependencies({
      gateway: async () => ({
        ...local.client,
        ...settingsParts,
        calls: fixtureCalls(local.client),
        files: { ...settingsParts.files, read: localFetch },
      }),
      gatewayStore: { read: () => [], write: () => {} },
      connectRemote: async () => ({
        ...remote.client,
        productSession: { gatewayId: "cloud-1" },
        files: { ...settingsParts.files, read: remoteFetch },
      }),
    })
    if (!gatewayRegistry) throw new Error("missing gateway registry")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: "test",
    })
    const remoteConversation = qualifyEntityId("cloud-1", conversation)
    const file = { digest: `sha256:${"a".repeat(64)}`, mimeType: "image/png", size: 6 }
    const signal = new AbortController().signal
    await expect(heldFiles(remoteConversation, file, signal)).resolves.toBe(remoteBytes)
    expect(remoteFetch).toHaveBeenCalledExactlyOnceWith(
      { conversationId: conversation, ...file },
      { signal },
    )
    expect(localFetch).not.toHaveBeenCalled()
    await expect(heldFiles(conversation, file, signal)).resolves.toBe(localBytes)
    expect(localFetch).toHaveBeenCalledExactlyOnceWith(
      { conversationId: conversation, ...file },
      { signal },
    )

    remote.setState({ status: "closed", error: new Error("offline") })
    await expect(heldFiles(remoteConversation, file, signal)).rejects.toMatchObject({
      reason: "unavailable",
    })
    await gatewayRegistry.remove("cloud-1")
    await expect(heldFiles(remoteConversation, file, signal)).rejects.toMatchObject({
      reason: "unavailable",
    })
    expect(remoteFetch).toHaveBeenCalledTimes(1)
    expect(localFetch).toHaveBeenCalledTimes(1)
  })

  it("ACCOUNTKEY-005 workspace-switched: approvals stay with the window's own gateway", async () => {
    const local = fakeGateway()
    const remote = fakeGateway()
    const keyOf = (serverAccess: boolean) => {
      const status = { state: "ready" as const, serverAccess }
      return answeringClient({
        "agents.describe": () => {
          throw losing()
        },
        "accountKey.status": () => status,
        "accountKey.approvals": () => ({ approvals: [] }),
        "accountKey.approve": ({ requestId }) => ({ requestId, status }),
      })
    }
    const here = keyOf(false)
    const there = keyOf(true)
    const { gatewayRegistry, activeWorkspace, cloud, ownCloud } =
      createDesktopDependencies({
        gateway: async () => ({
          ...local.client,
          ...settingsParts,
          calls: here.calls,
        }),
        gatewayStore: { read: () => [], write: () => {} },
        connectRemote: async () => ({
          ...remote.client,
          ...settingsParts,
          calls: there.calls,
          productSession: { gatewayId: "cloud-1" },
        }),
      })
    if (!gatewayRegistry || !activeWorkspace) throw new Error("missing workspaces")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: `nessa-hosted:${JSON.stringify({ token: "sample", expiresAt: 9_999_999_999_999 })}`,
    })
    activeWorkspace.switchWorkspace("cloud-1")
    expect(await cloud?.accountKey?.standing()).toMatchObject({ servers: "servers" })
    expect(await ownCloud?.accountKey?.standing()).toMatchObject({ servers: "only_me" })
    expect([cloud?.vaultHere?.(), ownCloud?.vaultHere?.()]).toEqual([false, true])
    await ownCloud?.accountKey?.change("id", {
      kind: "approve",
      requestId: "a".repeat(32),
      number: "418207",
    })
    const approvals = ({ asked }: typeof here) =>
      asked.filter(({ method }) => method === "accountKey.approve")
    expect(approvals(here)).toHaveLength(1)
    expect(approvals(there)).toEqual([])
    gatewayRegistry.dispose()
  })

  it("is the gateway's when composition can connect to one, which it does on first need", async () => {
    const gateway = fakeGateway()
    let connects = 0
    const { workspace, widgets } = createDesktopDependencies({
      gateway: () => {
        connects++
        return Promise.resolve({
          ...gateway.client,
          ...settingsParts,
          calls: fixtureCalls(gateway.client),
        })
      },
    })
    // Not the sample: none of its plugins.
    expect(widgets.natives()).toEqual([])
    expect(connects).toBe(0)
    await workspace.index()
    expect(connects).toBe(1)
    expect(gateway.count("followList")).toBe(1)
  })

  it("learns the gateway's agents from the client it connected, without setup asking", async () => {
    const gateway = fakeGateway()
    const answer = {
      gatewayEpoch: "1".repeat(32),
      snapshotId: 2,
      agents: [{ ...described.agents[0], displayName: "Described here" }],
    }
    learnAgents({
      gatewayEpoch: "1".repeat(32),
      snapshotId: 1,
      agents: [],
    } as unknown as AgentsDescribeResult)
    const { workspace } = createDesktopDependencies({
      gateway: () =>
        Promise.resolve({
          ...gateway.client,
          ...settingsParts,
          calls: fixtureCalls(
            gateway.client,
            answeringClient({
              "agents.describe": () => answer as AgentsDescribeResult,
            }).calls,
          ),
        }),
    })
    expect(agentChoices()).toEqual([])
    await workspace.index()
    await vi.waitFor(() =>
      expect(agentChoices().map((choice) => choice.name)).toEqual(["Described here"]),
    )
  })

  it("gives Settings the gateway source's own client for its MCP servers, and none without one", async () => {
    const gateway = fakeGateway()
    let connects = 0
    const dependencies = createDesktopDependencies({
      gateway: () => {
        connects++
        return Promise.resolve({
          ...gateway.client,
          ...settingsParts,
          calls: fixtureCalls(
            gateway.client,
            answeringClient({
              "agents.describe": () => {
                throw losing()
              },
              "mcpServers.list": () => ({ complete: true, revision: "r1", servers: [] }),
            }).calls,
          ),
        })
      },
    })
    await dependencies.workspace.index()
    await expect(dependencies.mcpServers?.list()).resolves.toEqual({
      ok: true,
      value: { revision: "r1", servers: [] },
    })
    // The one client the workspace connected, not a second connection.
    expect(connects).toBe(1)
    expect(
      createDesktopDependencies({ sample: sampleWorkspace }).mcpServers,
    ).toBeUndefined()
    expect(
      createDesktopDependencies({ workspace: fakeSource() }).mcpServers,
    ).toBeUndefined()
  })

  it("gives Settings the cookie-helper source composition names, and none without one", () => {
    const cookieHelpers = {
      read: () => Promise.resolve({ kind: "helpers" as const, helpers: [] }),
    }
    expect(
      createDesktopDependencies({ sample: sampleWorkspace, cookieHelpers }).cookieHelpers,
    ).toBe(cookieHelpers)
    expect(
      createDesktopDependencies({ sample: sampleWorkspace }).cookieHelpers,
    ).toBeUndefined()
  })

  it("is the source composition names, ahead of a gateway", () => {
    const named = fakeSource()
    expect(
      createDesktopDependencies({
        workspace: named,
        gateway: () => Promise.reject(new Error("never asked")),
      }).workspace,
    ).toBe(named)
  })

  it("omits launchSources when mockAgents is disabled", () => {
    const gateway = fakeGateway()
    const connect = () =>
      Promise.resolve({
        ...gateway.client,
        ...settingsParts,
        calls: fixtureCalls(gateway.client),
      })
    expect(
      createDesktopDependencies({ gateway: connect, mockAgents: false }).launchSources,
    ).toBeUndefined()
    expect(
      createDesktopDependencies({ gateway: connect, mockAgents: true }).launchSources,
    ).toBeDefined()
  })

  it("wires workspace list updates into decisionInsights invalidation", async () => {
    const gateway = fakeGateway()
    const conversationId = "00000000-0000-4000-8000-000000000077"
    const askId = "c".repeat(32)
    gateway.rows.set(conversationId, {
      conversationId,
      title: "Release check",
      preview: "Waiting on decision",
      createdAtMs: 1_000,
      updatedAtMs: 2_000,
      running: false,
      archived: false,
      ask: {
        askId,
        question: "Ship Friday?",
        choices: [
          { label: "Ship now", consequence: "Fast" },
          { label: "Monday", consequence: "Safe" },
        ],
        recommended: 0,
        reason: "Fast",
        askedAtMs: 1_900,
      },
    })
    const { workspace, decisionInsights } = createDesktopDependencies({
      gateway: async () => ({
        ...gateway.client,
        ...settingsParts,
        calls: fixtureCalls(
          gateway.client,
          answeringClient({
            ...undescribed,
            "decision.helperQueue": () => ({
              screening: 0,
              returned: [],
              answered: [],
              truncated: false,
            }),
          }).calls,
        ),
      }),
    })
    if (!decisionInsights) throw new Error("missing decisionInsights source")

    await workspace.index()
    const notified = vi.fn()
    const unsubscribe = decisionInsights.subscribe(notified)

    gateway.rows.set(conversationId, {
      conversationId,
      title: "Release check",
      preview: "Auto-picked Ship now",
      createdAtMs: 1_000,
      updatedAtMs: 3_000,
      running: false,
      archived: false,
    })
    gateway.publishList()
    await vi.waitFor(() => expect(notified).toHaveBeenCalledTimes(1))

    gateway.rows.set(conversationId, {
      conversationId,
      title: "Release check",
      preview: "Auto-picked Ship now",
      createdAtMs: 1_000,
      updatedAtMs: 3_001,
      running: false,
      archived: false,
    })
    gateway.publishList()
    await vi.waitFor(() => expect(notified).toHaveBeenCalledTimes(2))

    unsubscribe()
  })
})
